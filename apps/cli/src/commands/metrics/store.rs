//! Arquivos de métricas em `work/metrics/` (RN-07): formato, leitura e a soma das coletas.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::attribution::Target;
use super::cursors::{inline_list, inline_map, locks_dir, Lock};
use super::transcript::Usage;
use super::Weights;
use crate::harness::Harness;

const MIXED_SOURCE: &str = "mixed";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageTotals {
    pub calls: u64,
    pub equivalent: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricsFile {
    pub spec: String,
    pub task: Option<String>,
    pub source: String,
    pub version: String,
    pub versions_seen: Vec<String>,
    pub stages: BTreeMap<String, StageTotals>,
    pub calls: u64,
    pub turns: u64,
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub equivalent: u64,
    pub active_seconds: u64,
    pub waits: u64,
    pub wait_seconds: u64,
    pub max_context: u64,
    pub main_max_context: u64,
    pub truncated_outputs: u64,
}

impl MetricsFile {
    fn counters(&self) -> [(&'static str, u64); 13] {
        [
            ("calls", self.calls),
            ("turns", self.turns),
            ("input", self.input),
            ("cache_read", self.cache_read),
            ("cache_write", self.cache_write),
            ("output", self.output),
            ("equivalent", self.equivalent),
            ("active_seconds", self.active_seconds),
            ("waits", self.waits),
            ("wait_seconds", self.wait_seconds),
            ("max_context", self.max_context),
            ("main_max_context", self.main_max_context),
            ("truncated_outputs", self.truncated_outputs),
        ]
    }

    fn counter_mut(&mut self, key: &str) -> Option<&mut u64> {
        Some(match key {
            "calls" => &mut self.calls,
            "turns" => &mut self.turns,
            "input" => &mut self.input,
            "cache_read" => &mut self.cache_read,
            "cache_write" => &mut self.cache_write,
            "output" => &mut self.output,
            "equivalent" => &mut self.equivalent,
            "active_seconds" => &mut self.active_seconds,
            "waits" => &mut self.waits,
            "wait_seconds" => &mut self.wait_seconds,
            "max_context" => &mut self.max_context,
            "main_max_context" => &mut self.main_max_context,
            "truncated_outputs" => &mut self.truncated_outputs,
            _ => return None,
        })
    }

    fn usage(&self) -> Usage {
        Usage {
            input: self.input,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            output: self.output,
        }
    }
}

pub fn render(file: &MetricsFile) -> String {
    let mut text = String::new();
    if !file.spec.is_empty() {
        text.push_str(&format!("spec: {}\n", file.spec));
    }
    if let Some(task) = &file.task {
        text.push_str(&format!("task: {task}\n"));
    }
    text.push_str(&format!(
        "source: {}\nversion: {}\n",
        file.source, file.version
    ));
    text.push_str(&format!(
        "versions_seen: [{}]\n",
        file.versions_seen.join(", ")
    ));
    if !file.stages.is_empty() {
        text.push_str("stages:\n");
        for (stage, totals) in &file.stages {
            text.push_str(&format!(
                "  {stage}: {{ calls: {}, equivalent: {} }}\n",
                totals.calls, totals.equivalent
            ));
        }
    }
    for (key, value) in file.counters() {
        text.push_str(&format!("{key}: {value}\n"));
    }
    text
}

pub fn parse(text: &str) -> MetricsFile {
    let mut file = MetricsFile::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if line.starts_with(' ') {
            file.stages
                .insert(key.trim().to_string(), stage_totals(value));
            continue;
        }
        match key {
            "spec" => file.spec = value.to_string(),
            "task" => file.task = Some(value.to_string()),
            "source" => file.source = value.to_string(),
            "version" => file.version = value.to_string(),
            "versions_seen" => file.versions_seen = inline_list(value),
            _ => {
                if let Some(counter) = file.counter_mut(key) {
                    *counter = value.parse().unwrap_or(0);
                }
            }
        }
    }
    file
}

fn stage_totals(value: &str) -> StageTotals {
    let pairs = inline_map(value);
    let number = |key: &str| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .and_then(|(_, value)| value.parse().ok())
            .unwrap_or(0)
    };
    StageTotals {
        calls: number("calls"),
        equivalent: number("equivalent"),
    }
}

pub fn read_file(path: &Path) -> Option<MetricsFile> {
    fs::read_to_string(path).ok().map(|text| parse(&text))
}

pub fn metrics_dir(harness: &Harness) -> PathBuf {
    harness.root.join("work/metrics")
}

/// Arquivos de métricas de uma spec, em ordem de nome; sem a pasta, nenhum.
pub fn load_spec_metrics(metrics_dir: &Path, spec_id: &str) -> Result<Vec<MetricsFile>> {
    let dir = metrics_dir.join(spec_id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("{} não foi lida", dir.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
        .collect();
    paths.sort();
    Ok(paths.iter().filter_map(|path| read_file(path)).collect())
}

/// Somas de uma coleta por alvo, ainda não gravadas.
#[derive(Debug, Default)]
pub struct Pending {
    pub deltas: BTreeMap<Target, MetricsFile>,
}

impl Pending {
    fn delta(&mut self, target: &Target) -> &mut MetricsFile {
        self.deltas.entry(target.clone()).or_default()
    }

    pub fn add_call(&mut self, target: &Target, usage: &Usage, weights: &Weights) {
        let delta = self.delta(target);
        delta.calls += 1;
        delta.input += usage.input;
        delta.cache_read += usage.cache_read;
        delta.cache_write += usage.cache_write;
        delta.output += usage.output;
        if let Target::Spec { stage, .. } = target {
            let totals = delta.stages.entry(stage.clone()).or_default();
            totals.calls += 1;
            totals.equivalent += weights.equivalent(usage);
        }
    }

    pub fn add_context(&mut self, target: &Target, context: u64, main: bool) {
        let delta = self.delta(target);
        delta.max_context = delta.max_context.max(context);
        if main {
            delta.main_max_context = delta.main_max_context.max(context);
        }
    }

    pub fn add_interval(&mut self, target: &Target, seconds: u64, gap: u64) {
        let delta = self.delta(target);
        if seconds <= gap {
            delta.active_seconds += seconds;
        } else {
            delta.waits += 1;
            delta.wait_seconds += seconds;
        }
    }

    pub fn add_truncated(&mut self, target: &Target) {
        self.delta(target).truncated_outputs += 1;
    }

    pub fn add_turn(&mut self, target: &Target) {
        self.delta(target).turns += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.deltas.is_empty()
    }
}

/// Grava as somas: trava todos os arquivos antes, para uma trava ocupada não gravar nada (CB-14).
pub fn flush(
    harness: &Harness,
    pending: &Pending,
    weights: &Weights,
    version: &str,
    source: &str,
) -> Result<()> {
    let locks_dir = locks_dir(harness);
    let _locks = pending
        .deltas
        .keys()
        .map(|target| Lock::acquire(&locks_dir, &target.lock_name()))
        .collect::<Result<Vec<Lock>>>()?;
    let dir = metrics_dir(harness);
    for (target, delta) in &pending.deltas {
        let path = target.file(&dir);
        let mut file = read_file(&path).unwrap_or_else(|| new_file(target));
        merge(&mut file, delta);
        file.equivalent = weights.equivalent(&file.usage());
        file.version = version.to_string();
        if !file.versions_seen.iter().any(|seen| seen == version) {
            file.versions_seen.push(version.to_string());
        }
        file.source = merged_source(&file.source, source);
        write_file(&path, &file)?;
    }
    Ok(())
}

/// Fonte de um arquivo: a da coleta num arquivo novo, `mixed` quando leitura e estimativa se juntam
/// (RN-05).
fn merged_source(old: &str, new: &str) -> String {
    if old.is_empty() || old == new {
        new.to_string()
    } else {
        MIXED_SOURCE.to_string()
    }
}

fn new_file(target: &Target) -> MetricsFile {
    let (spec, task) = match target {
        Target::Unscoped => (String::new(), None),
        Target::Task { spec, task } => (spec.clone(), Some(task.clone())),
        Target::Spec { spec, .. } => (spec.clone(), None),
    };
    MetricsFile {
        spec,
        task,
        ..MetricsFile::default()
    }
}

fn merge(file: &mut MetricsFile, delta: &MetricsFile) {
    for (key, value) in delta.counters() {
        let Some(counter) = file.counter_mut(key) else {
            continue;
        };
        if key.ends_with("max_context") {
            *counter = (*counter).max(value);
        } else {
            *counter += value;
        }
    }
    for (stage, totals) in &delta.stages {
        let entry = file.stages.entry(stage.clone()).or_default();
        entry.calls += totals.calls;
        entry.equivalent += totals.equivalent;
    }
}

fn write_file(path: &Path, file: &MetricsFile) -> Result<()> {
    let dir = path.parent().context("arquivo de métricas sem pasta")?;
    fs::create_dir_all(dir).with_context(|| format!("pasta {} não foi criada", dir.display()))?;
    let temporary = path.with_extension("yml.tmp");
    fs::write(&temporary, render(file))
        .with_context(|| format!("{} não foi gravado", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("{} não foi gravado", path.display()))
}
