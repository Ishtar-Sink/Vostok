//! Relatório de métricas por tarefa, spec e projeto, em texto e em JSON (SPEC-104 RF-13, RF-14, RF-19).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::alarms::{self, Alert};
use super::attribution::Ids;
use super::compare::{self, Comparison};
use super::counters::{self, TaskCounters};
use super::store::{self, MetricsFile};
use super::stories::{self, StoryLine};
use super::task_stages;
use crate::commands::project::{self, is_project_id};
use crate::harness::Harness;

pub(crate) const PREP: &str = "preparo";
const EXECUTION: &str = "execucao";
const CLOSING: &str = "fechamento";
const TRANSCRIPT: &str = "transcript";
const MIXED: &str = "mixed";
const NO_SOURCE: &str = "none";
/// Escopo do relatório sem spec nem projeto: todas as specs medidas.
const ALL_SCOPE: &str = "all";
pub(super) const NO_DATA: &str = "sem dado";
pub(super) const SEPARATOR: &str = " · ";

#[derive(Debug, clap::Args)]
pub struct ReportArgs {
    pub spec_id: Option<String>,
    pub task_id: Option<String>,
    #[arg(long)]
    pub projeto: Option<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long, conflicts_with = "desde")]
    pub compare: Option<String>,
    #[arg(long)]
    pub desde: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    pub calls: u64,
    pub equivalent: u64,
    pub turns: u64,
    pub active_seconds: u64,
    pub waits: u64,
    pub loops: u64,
    pub rework: u64,
    pub questions: u64,
}

impl Totals {
    fn add(&mut self, other: &Totals) {
        self.calls += other.calls;
        self.equivalent += other.equivalent;
        self.turns += other.turns;
        self.active_seconds += other.active_seconds;
        self.waits += other.waits;
        self.loops += other.loops;
        self.rework += other.rework;
        self.questions += other.questions;
    }
}

#[derive(Debug, Clone, Default)]
pub struct TaskLine {
    pub id: String,
    pub metrics: Option<MetricsFile>,
    pub loops: u64,
    pub rework: u64,
    pub record_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct SpecReport {
    pub id: String,
    pub source: String,
    pub totals: Totals,
    /// Tokens equivalentes do preparo, da execução e do fechamento.
    pub stages: (u64, u64, u64),
    pub tasks: Vec<TaskLine>,
    pub(crate) stories: Vec<StoryLine>,
    pub record_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub scope: String,
    pub specs: Vec<SpecReport>,
    pub compare: Option<Comparison>,
    pub alerts: Vec<Alert>,
}

impl Report {
    /// Formato do contrato `metrics-report-json`.
    pub fn to_json(&self) -> Value {
        json!({
            "scope": self.scope,
            "specs": self.specs.iter().map(spec_json).collect::<Vec<_>>(),
            "compare": self.compare.as_ref().map_or(json!([]), compare::to_json),
            "alerts": alarms::to_json(&self.alerts),
        })
    }

    pub fn text(&self) -> String {
        let mut lines = Vec::new();
        if is_project_id(&self.scope) {
            let mut sum = Totals::default();
            self.specs.iter().for_each(|spec| sum.add(&spec.totals));
            let (scope, count) = (&self.scope, self.specs.len());
            lines.push(format!("{scope}{SEPARATOR}{count} specs"));
            lines.push(measured_total(&sum));
        }
        self.specs
            .iter()
            .for_each(|spec| spec_lines(spec, &mut lines));
        lines.extend(alarms::section(&self.alerts));
        if let Some(comparison) = &self.compare {
            lines.push(String::new());
            lines.extend(compare::lines(comparison));
        }
        lines.iter().map(|line| format!("{line}\n")).collect()
    }
}

fn spec_json(spec: &SpecReport) -> Value {
    let totals = &spec.totals;
    let tasks: Vec<Value> = spec
        .tasks
        .iter()
        .filter_map(|task| task.metrics.as_ref().map(|file| (task, file)))
        .map(|(task, file)| {
            json!({ "id": task.id, "version": file.version, "equivalent": file.equivalent, "calls": file.calls,
                "preparo": task_stages::prep_of(file), "execucao": task_stages::execution_of(file) })
        })
        .collect();
    let mut value = json!({
        "id": spec.id,
        "source": spec.source,
        "totals": {
            "calls": totals.calls, "equivalent": totals.equivalent, "turns": totals.turns,
            "active_seconds": totals.active_seconds, "waits": totals.waits, "loops": totals.loops,
            "rework": totals.rework, "questions": totals.questions,
        },
        "stages": { PREP: spec.stages.0, EXECUTION: spec.stages.1, CLOSING: spec.stages.2 },
        "tasks": tasks,
    });
    stories::add_json(&mut value, &spec.stories);
    value
}

pub fn run(args: ReportArgs) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let report = build(&harness, &args)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report.to_json())?);
    } else {
        print!("{}", report.text());
    }
    Ok(())
}

fn build(harness: &Harness, args: &ReportArgs) -> Result<Report> {
    let (scope, ids) = match (&args.projeto, &args.spec_id) {
        (Some(project_id), _) => (project_id.clone(), project_specs(harness, project_id)?),
        (None, Some(spec_id)) => (spec_id.clone(), vec![spec_id.clone()]),
        (None, None) => (ALL_SCOPE.to_string(), measured_specs(harness)),
    };
    let mut specs = ids
        .iter()
        .map(|spec_id| spec_report(harness, spec_id))
        .collect::<Result<Vec<_>>>()?;
    if let (None, Some(task_id), Some(spec)) = (&args.projeto, &args.task_id, specs.first_mut()) {
        if !spec.tasks.iter().any(|task| task.id == *task_id) {
            bail!("tarefa {task_id} sem métricas nem pasta em {}", spec.id);
        }
        spec.tasks.retain(|task| task.id == *task_id);
        spec.stories.clear();
    }
    let alerts = alarms::report_alerts(harness, &ids)?;
    let compare = compare::requested(harness, args.compare.as_deref(), args.desde.as_deref())?;
    Ok(Report {
        scope,
        specs,
        compare,
        alerts,
    })
}

fn project_specs(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    let children = project::children(harness, project_id)?;
    if children.is_empty() {
        bail!("projeto {project_id} sem specs filhas; confira o ID");
    }
    Ok(children.into_iter().map(|child| child.id).collect())
}

fn measured_specs(harness: &Harness) -> Vec<String> {
    let prefix = Ids::load(harness).spec_prefix;
    let Ok(entries) = fs::read_dir(store::metrics_dir(harness)) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.starts_with(&format!("{prefix}-")))
        .collect();
    ids.sort();
    ids
}

pub fn spec_report(harness: &Harness, spec_id: &str) -> Result<SpecReport> {
    let metrics_dir = store::metrics_dir(harness);
    let files = store::load_spec_metrics(&metrics_dir, spec_id)?;
    let counters = counters::task_counters(harness, spec_id);
    let known = metrics_dir.join(spec_id).is_dir()
        || !counters.is_empty()
        || spec_file_exists(harness, spec_id);
    if !known {
        bail!("spec {spec_id} sem métricas, tarefas nem arquivo de spec; confira o ID");
    }
    let tasks = task_lines(&files, counters);
    let sum = |value: fn(&MetricsFile) -> u64| files.iter().map(value).sum();
    let totals = Totals {
        calls: sum(|file| file.calls),
        equivalent: sum(|file| file.equivalent),
        turns: sum(|file| file.turns),
        active_seconds: sum(|file| file.active_seconds),
        waits: sum(|file| file.waits),
        loops: tasks.iter().map(|task| task.loops).sum(),
        rework: tasks.iter().map(|task| task.rework).sum(),
        questions: counters::questions(harness, spec_id),
    };
    Ok(SpecReport {
        id: spec_id.to_string(),
        source: source_of(&files),
        totals,
        stages: stages_of(&files),
        record_seconds: tasks.iter().map(|task| task.record_seconds).sum(),
        stories: stories::of(harness, spec_id, &tasks)?,
        tasks,
    })
}

fn task_lines(files: &[MetricsFile], counters: Vec<TaskCounters>) -> Vec<TaskLine> {
    let mut lines: BTreeMap<String, TaskLine> = BTreeMap::new();
    for file in files {
        if let Some(task) = &file.task {
            let line = lines.entry(task.clone()).or_default();
            (line.id, line.metrics) = (task.clone(), Some(file.clone()));
        }
    }
    for counter in counters {
        let line = lines.entry(counter.id.clone()).or_default();
        (line.id, line.loops, line.rework) = (counter.id, counter.loops, counter.rework);
        line.record_seconds = counter.record_seconds;
    }
    lines.into_values().collect()
}

/// Fonte comum dos arquivos, `mixed` quando diferem e `none` sem arquivos.
fn source_of(files: &[MetricsFile]) -> String {
    match files.first() {
        None => NO_SOURCE,
        Some(first) if files.iter().all(|file| file.source == first.source) => &first.source,
        Some(_) => MIXED,
    }
    .to_string()
}

/// Preparo e fechamento do `spec.yml`; a execução soma a etapa da spec e todas as tarefas.
pub(crate) fn stages_of(files: &[MetricsFile]) -> (u64, u64, u64) {
    let stage = |file: &MetricsFile, name: &str| file.stages.get(name).map_or(0, |s| s.equivalent);
    let mut stages = (0, 0, 0);
    for file in files {
        if file.task.is_some() {
            stages.0 += task_stages::prep_of(file);
            stages.1 += task_stages::execution_of(file);
            continue;
        }
        stages.0 += stage(file, PREP);
        stages.1 += stage(file, EXECUTION);
        stages.2 += stage(file, CLOSING);
    }
    stages
}

/// Arquivo `<SPEC_ID>-*.md` em `paths.specs` (subpastas incluídas) ou a spec arquivada.
fn spec_file_exists(harness: &Harness, spec_id: &str) -> bool {
    let archived = harness
        .path("archive")
        .is_ok_and(|dir| dir.join(spec_id).join("spec.md").is_file());
    archived
        || harness
            .path("specs")
            .is_ok_and(|dir| has_spec_file(&dir, &format!("{spec_id}-")))
}

fn has_spec_file(dir: &Path, prefix: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        (path.is_dir() && has_spec_file(&path, prefix))
            || (name.starts_with(prefix) && name.ends_with(".md"))
    })
}

fn spec_lines(spec: &SpecReport, lines: &mut Vec<String>) {
    if spec.source == NO_SOURCE {
        lines.push(format!("{}{SEPARATOR}sem dados medidos", spec.id));
        lines.push(unmeasured_total(spec));
    } else {
        lines.push(format!("{}{SEPARATOR}fonte {}", spec.id, spec.source));
        lines.push(measured_total(&spec.totals));
        lines.extend(stage_line(spec.stages));
    }
    lines.extend(spec.tasks.iter().map(task_line));
    lines.extend(stories::text_lines(&spec.stories));
}

fn measured_total(totals: &Totals) -> String {
    format!(
        "  total: tokens equivalentes {} · chamadas {} · turnos {} · tempo ativo {} s · esperas {} · voltas {} · retrabalho {} · perguntas {}",
        totals.equivalent, totals.calls, totals.turns, totals.active_seconds, totals.waits,
        totals.loops, totals.rework, totals.questions
    )
}

fn unmeasured_total(spec: &SpecReport) -> String {
    let totals = &spec.totals;
    format!(
        "  total: tokens equivalentes {NO_DATA} · chamadas {NO_DATA} · tempo pelo registro {} s · voltas {} · retrabalho {} · perguntas {}",
        spec.record_seconds, totals.loops, totals.rework, totals.questions
    )
}

/// Parte de cada etapa sobre a soma das três, em porcentagem arredondada; sem linha com soma 0.
fn stage_line((prep, execution, closing): (u64, u64, u64)) -> Option<String> {
    let sum = prep + execution + closing;
    if sum == 0 {
        return None;
    }
    let share = |value: u64| (value as f64 * 100.0 / sum as f64).round() as u64;
    let (prep, execution, closing) = (share(prep), share(execution), share(closing));
    Some(format!(
        "  etapas: preparo {prep}% · execução {execution}% · fechamento {closing}%"
    ))
}

fn task_line(task: &TaskLine) -> String {
    let Some(file) = &task.metrics else {
        return format!(
            "  {}: tokens equivalentes {NO_DATA} · tempo pelo registro {} s · voltas {} · retrabalho {}",
            task.id, task.record_seconds, task.loops, task.rework
        );
    };
    let label = if file.source == TRANSCRIPT {
        file.version.clone()
    } else {
        format!("{}, {}", file.version, file.source)
    };
    format!(
        "  {} ({label}): {} · tokens equivalentes {} · chamadas {} · turnos {} · tempo ativo {} s · esperas {} · voltas {} · retrabalho {}",
        task.id, task_stages::summary(file), file.equivalent, file.calls, file.turns, file.active_seconds, file.waits,
        task.loops, task.rework
    )
}

/// Consumo de uma spec para o documento final (RF-20).
#[derive(Debug, Clone, PartialEq)]
pub struct Consumption {
    pub equivalent: u64,
    pub calls: u64,
    pub stage_shares: (f64, f64, f64),
    pub tasks: u64,
    pub per_task_equivalent: u64,
    pub per_task_calls: u64,
}

pub fn spec_consumption(harness: &Harness, spec_id: &str) -> Option<Consumption> {
    let files = store::load_spec_metrics(&store::metrics_dir(harness), spec_id).ok()?;
    if files.is_empty() {
        return None;
    }
    let (prep, execution, closing) = stages_of(&files);
    let sum = (prep + execution + closing) as f64;
    let share = |value: u64| if sum == 0.0 { 0.0 } else { value as f64 / sum };
    let tasks: Vec<&MetricsFile> = files.iter().filter(|file| file.task.is_some()).collect();
    let count = tasks.len() as u64;
    let average = |value: u64| value.checked_div(count).unwrap_or(0);
    Some(Consumption {
        equivalent: files.iter().map(|file| file.equivalent).sum(),
        calls: files.iter().map(|file| file.calls).sum(),
        stage_shares: (share(prep), share(execution), share(closing)),
        tasks: count,
        per_task_equivalent: average(tasks.iter().map(|file| file.equivalent).sum()),
        per_task_calls: average(tasks.iter().map(|file| file.calls).sum()),
    })
}
