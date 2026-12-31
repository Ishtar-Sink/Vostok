//! `vostok loops suggest`: limites sugeridos pelas specs arquivadas, sem gravar nada (SPEC-097).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{limits, list, voltas_file, Scope, Signal};
use crate::commands::project;
use crate::commands::quick::task_ref::is_quick_id;
use crate::harness::Harness;

pub(super) fn suggest(harness: &Harness) -> String {
    let limits = limits(harness);
    let samples = archived_samples(harness);
    let mut out = String::new();
    if samples.is_empty() {
        out.push_str("Sem histórico: nenhuma spec arquivada em work/.archive.\n\n");
    }
    out.push_str("| Sinal | Teto | P75 | Amostras |\n|---|---|---|---|\n");
    for signal in Signal::ALL {
        let mut values: Vec<u32> = samples
            .iter()
            .filter_map(|spec| spec.get(&signal).copied())
            .collect();
        values.sort_unstable();
        let p75 = percentile_75(&values).map_or_else(|| "-".to_string(), |v| v.to_string());
        out.push_str(&format!(
            "| {} | {} | {p75} | {} |\n",
            signal.key(),
            limits.limit(signal),
            values.len()
        ));
    }
    out.push_str(&format!(
        "\nbrake_multiplier: {}\n",
        limits.brake_multiplier
    ));
    out
}

/// P75 pelo posto mais próximo: posição `ceil(0,75 × n)`, base 1, nas amostras ordenadas.
fn percentile_75(sorted: &[u32]) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (3 * sorted.len()).div_ceil(4);
    Some(sorted[rank - 1])
}

/// Uma amostra por spec arquivada: a maior contagem de cada sinal da tabela de voltas, quando há
/// tabela, e, em toda spec, o maior `adjustments` das tarefas no sinal `ajustes-tarefa`.
fn archived_samples(harness: &Harness) -> Vec<BTreeMap<Signal, u32>> {
    let archive = harness
        .path("archive")
        .unwrap_or_else(|_| harness.root.join("work/.archive"));
    let Ok(entries) = fs::read_dir(&archive) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|dir| {
            let id = dir.file_name()?.to_str()?.to_string();
            if project::is_project_id(&id) || is_quick_id(&id) {
                return None;
            }
            Some(spec_sample(harness, &id, dir))
        })
        .collect()
}

fn spec_sample(harness: &Harness, id: &str, dir: &Path) -> BTreeMap<Signal, u32> {
    let scope = Scope::Spec(id.to_string());
    let mut sample = BTreeMap::new();
    if voltas_file(harness, &scope).is_file() {
        let loops = list(harness, &scope);
        for signal in Signal::ALL {
            let highest = loops
                .iter()
                .filter(|volta| volta.signal == signal)
                .map(|volta| volta.count)
                .max()
                .unwrap_or(0);
            sample.insert(signal, highest);
        }
    }
    let adjustments = max_adjustments(&dir.join("tasks"));
    let entry = sample.entry(Signal::TaskAdjustments).or_insert(0);
    *entry = (*entry).max(adjustments);
    sample
}

/// Maior `adjustments` de `tasks/*/estado.yml` e do front-matter de `tasks/*.md`.
fn max_adjustments(tasks: &Path) -> u32 {
    let Ok(entries) = fs::read_dir(tasks) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let file = if path.is_dir() {
                path.join("estado.yml")
            } else if path.extension().is_some_and(|ext| ext == "md") {
                path
            } else {
                return None;
            };
            fs::read_to_string(file).ok()
        })
        .filter_map(|content| adjustments_of(&content))
        .max()
        .unwrap_or(0)
}

/// Valor de `adjustments:` no YAML ou no front-matter (até o segundo `---`).
fn adjustments_of(content: &str) -> Option<u32> {
    let mut fences = 0;
    for line in content.lines() {
        if line.trim_end() == "---" {
            fences += 1;
            if fences == 2 {
                break;
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("adjustments:") {
            return value.trim().parse().ok();
        }
    }
    None
}
