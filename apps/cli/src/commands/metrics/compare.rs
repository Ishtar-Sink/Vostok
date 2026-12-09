//! Comparação das médias por tarefa entre versões do vostok, com a linha de base do estudo (SPEC-104 RF-16, RF-17).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::store::{self, MetricsFile};
use super::MetricsConfig;
use crate::harness::Harness;

const CHANGELOG: &str = "CHANGELOG.md";
const SECTION_PREFIX: &str = "## [";
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareRow {
    pub version: String,
    pub baseline: bool,
    pub tasks: u64,
    pub equivalent_per_task: u64,
    pub calls_per_task: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub since: String,
    pub rows: Vec<CompareRow>,
    /// Efeito em porcentagem nos tokens equivalentes e nas chamadas por tarefa.
    pub effect: (i64, i64),
}

/// Comparação pedida por `--compare <SPEC_ID>` ou `--desde <VERSÃO>`; `None` sem nenhuma das duas.
pub fn requested(
    harness: &Harness,
    spec_id: Option<&str>,
    since: Option<&str>,
) -> Result<Option<Comparison>> {
    let since = match (spec_id, since) {
        (Some(spec_id), _) => changelog_version(project_root(harness), spec_id)?,
        (None, Some(version)) => version.to_string(),
        (None, None) => return Ok(None),
    };
    let config = super::load_config(harness);
    Ok(Some(compare(harness, &config, &since)?))
}

fn project_root(harness: &Harness) -> &Path {
    harness.root.parent().unwrap_or(&harness.root)
}

/// Primeira versão do `CHANGELOG.md` cuja seção cita a spec.
pub fn changelog_version(root: &Path, spec_id: &str) -> Result<String> {
    let text = fs::read_to_string(root.join(CHANGELOG)).unwrap_or_default();
    let citation = format!("({spec_id})");
    let mut current: Option<&str> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(SECTION_PREFIX) {
            current = rest.split(']').next();
        } else if let (Some(version), true) = (current, line.contains(&citation)) {
            return Ok(version.to_string());
        }
    }
    bail!("a {spec_id} não aparece no CHANGELOG.md; informe a versão com --desde <VERSÃO>")
}

fn version_key(text: &str) -> Vec<u64> {
    text.split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

pub fn compare(harness: &Harness, config: &MetricsConfig, since: &str) -> Result<Comparison> {
    let mut groups: BTreeMap<Vec<u64>, (String, Vec<MetricsFile>)> = BTreeMap::new();
    for file in task_files(harness)? {
        let entry = groups
            .entry(version_key(&file.version))
            .or_insert_with(|| (file.version.clone(), Vec::new()));
        entry.1.push(file);
    }
    let mut rows: Vec<CompareRow> = groups
        .into_values()
        .map(|(version, files)| row_of(version, &files))
        .collect();
    let since_key = version_key(since);
    if !rows.iter().any(|row| version_key(&row.version) < since_key) {
        let base = &config.baseline;
        rows.insert(
            0,
            CompareRow {
                version: base.version.clone(),
                baseline: true,
                tasks: base.tasks,
                equivalent_per_task: base.equivalent_per_task,
                calls_per_task: base.calls_per_task,
            },
        );
    }
    let effect = effect(&rows, &since_key);
    Ok(Comparison {
        since: since.to_string(),
        rows,
        effect,
    })
}

/// Arquivos de tarefa de todas as specs medidas.
fn task_files(harness: &Harness) -> Result<Vec<MetricsFile>> {
    let dir = store::metrics_dir(harness);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    for entry in entries.flatten().filter(|entry| entry.path().is_dir()) {
        let spec = entry.file_name().to_string_lossy().into_owned();
        let loaded = store::load_spec_metrics(&dir, &spec)?;
        files.extend(loaded.into_iter().filter(|file| file.task.is_some()));
    }
    Ok(files)
}

fn row_of(version: String, files: &[MetricsFile]) -> CompareRow {
    let tasks = files.len() as u64;
    let average = |total: u64| total.checked_div(tasks).unwrap_or(0);
    CompareRow {
        version,
        baseline: false,
        tasks,
        equivalent_per_task: average(files.iter().map(|file| file.equivalent).sum()),
        calls_per_task: average(files.iter().map(|file| file.calls).sum()),
    }
}

/// Médias do antes e do depois ponderadas pelas tarefas; a linha de base pesa 1.
fn effect(rows: &[CompareRow], since_key: &[u64]) -> (i64, i64) {
    let (before, after): (Vec<&CompareRow>, Vec<&CompareRow>) = rows
        .iter()
        .partition(|row| version_key(&row.version).as_slice() < since_key);
    let weighted = |rows: &[&CompareRow], value: fn(&CompareRow) -> u64| {
        let weight = |row: &CompareRow| if row.baseline { 1 } else { row.tasks };
        let total: u64 = rows.iter().map(|row| weight(row)).sum();
        let sum: u64 = rows.iter().map(|row| value(row) * weight(row)).sum();
        if total == 0 {
            0.0
        } else {
            sum as f64 / total as f64
        }
    };
    let change = |value: fn(&CompareRow) -> u64| {
        let (old, new) = (weighted(&before, value), weighted(&after, value));
        if old == 0.0 {
            0
        } else {
            ((new - old) / old * PERCENT).round() as i64
        }
    };
    (
        change(|row| row.equivalent_per_task),
        change(|row| row.calls_per_task),
    )
}

pub fn lines(comparison: &Comparison) -> Vec<String> {
    let mut lines = vec![format!("Comparação a partir da {}", comparison.since)];
    for row in &comparison.rows {
        let label = if row.baseline {
            format!("{} (linha de base)", row.version)
        } else {
            row.version.clone()
        };
        lines.push(format!(
            "  {label}: tarefas {} · tokens equivalentes por tarefa {} · chamadas por tarefa {}",
            row.tasks, row.equivalent_per_task, row.calls_per_task
        ));
    }
    let (equivalent, calls) = comparison.effect;
    lines.push(format!(
        "  efeito: tokens equivalentes por tarefa {} · chamadas por tarefa {}",
        signed(equivalent),
        signed(calls)
    ));
    lines
}

fn signed(value: i64) -> String {
    if value > 0 {
        format!("+{value}%")
    } else {
        format!("{value}%")
    }
}

pub fn to_json(comparison: &Comparison) -> Value {
    let rows: Vec<Value> = comparison
        .rows
        .iter()
        .map(|row| {
            json!({
                "version": row.version, "baseline": row.baseline, "tasks": row.tasks,
                "equivalent_per_task": row.equivalent_per_task, "calls_per_task": row.calls_per_task,
            })
        })
        .collect();
    Value::Array(rows)
}
