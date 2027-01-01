//! Pontos de troca de sessão alcançados desde o aval: plano aprovado e onda fechada (SPEC-112, RF-15).

use std::collections::BTreeMap;
use std::fs;

use anyhow::Result;

use crate::changes;
use crate::commands::autonomy::record::Target;
use crate::commands::cycle::commit_plan::{self, Selection};
use crate::commands::project;
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::review::change_paths_of;
use crate::commands::spec::{self, TaskGate};
use crate::commands::task::{is_task_folder, layout, Tasks};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

const PLANNED: &str = "planned";

/// Um ponto em que vale continuar numa sessão nova; sem onda, é o plano aprovado.
pub(crate) struct Point {
    pub spec: String,
    pub wave: Option<usize>,
    pub at: String,
}

impl Point {
    pub(crate) fn name(&self) -> String {
        match self.wave {
            Some(wave) => format!("onda-{wave}"),
            None => "plano".to_string(),
        }
    }

    pub(crate) fn key(&self) -> String {
        format!("{}:{}", self.spec, self.name())
    }

    pub(crate) fn headline(&self) -> String {
        match self.wave {
            Some(wave) => format!("Onda {wave} da {} fechada.", self.spec),
            None => format!("Plano da {} aprovado.", self.spec),
        }
    }
}

pub(crate) fn concluded_at(tasks: &Tasks, spec: &str, id: &str) -> Option<String> {
    let file = tasks.task_file(spec, id);
    let record = match is_task_folder(&file) {
        true => file.join(&layout().record),
        false => file,
    };
    commit_plan::conclusion_time(&fs::read_to_string(record).unwrap_or_default())
}

/// Há commit ou bloqueio na proposta, ou arquivo mudado de tarefa em arquivo único.
pub(crate) fn has_leftover(
    harness: &Harness,
    tasks: &Tasks,
    spec: &str,
    ids: &[String],
) -> Result<bool> {
    let Ok(dirty) = changes::dirty_files(&harness.path("root")?) else {
        return Ok(false);
    };
    let selection = Selection {
        tasks: ids.to_vec(),
        wave: None,
    };
    let plan = commit_plan::plan(harness, spec, &selection)?;
    if !plan.commits.is_empty() || !plan.blocked.is_empty() {
        return Ok(true);
    }
    for id in ids {
        if is_task_folder(&tasks.task_file(spec, id)) {
            continue;
        }
        let paths = change_paths_of(harness, spec, id)?;
        if dirty.iter().any(|(path, _)| paths.contains(path)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Os pontos alcançados desde `since`, do mais antigo ao mais novo.
pub(crate) fn since(harness: &Harness, target: &Target, since: &str) -> Vec<Point> {
    let mut points = Vec::new();
    for spec in specs_of(harness, target) {
        points.extend(plan_point(harness, &spec, since));
        points.extend(closed_waves(harness, &spec, since));
    }
    points.sort_by_key(|point| (point.at.clone(), point.wave));
    points
}

fn specs_of(harness: &Harness, target: &Target) -> Vec<String> {
    match target {
        Target::Spec(id) => vec![id.clone()],
        Target::Task { spec, .. } if is_quick_id(spec) => Vec::new(),
        Target::Task { spec, .. } | Target::Story { spec, .. } => vec![spec.clone()],
        Target::Project(id) => project::children(harness, id)
            .unwrap_or_default()
            .into_iter()
            .map(|child| child.id)
            .collect(),
    }
}

fn plan_point(harness: &Harness, spec: &str, since: &str) -> Option<Point> {
    let file = project::spec_files(harness, spec)
        .ok()?
        .into_iter()
        .next()?;
    let history = frontmatter_get(&file, spec::STATUS_HISTORY_FIELD).ok()?;
    let planned = config_get(&harness.config_file("specs.yml"), "status.planned")
        .unwrap_or_else(|_| PLANNED.into());
    let at = history
        .split(';')
        .filter_map(|entry| entry.trim().split_once(' '))
        .find(|(date, status)| status.trim() == planned && *date >= since)
        .map(|(date, _)| date.to_string())?;
    Some(Point {
        spec: spec.to_string(),
        wave: None,
        at,
    })
}

fn closed_waves(harness: &Harness, spec: &str, since: &str) -> Vec<Point> {
    let Ok(tasks) = Tasks::new(harness.clone()) else {
        return Vec::new();
    };
    let mut waves: BTreeMap<usize, Vec<TaskGate>> = BTreeMap::new();
    for task in spec::spec_tasks(harness, spec).unwrap_or_default() {
        waves.entry(task.wave).or_default().push(task);
    }
    waves
        .into_iter()
        .filter_map(|(wave, members)| {
            let at = closed_at(&tasks, spec, &members)?;
            (at.as_str() >= since && !pending_commit(harness, &tasks, spec, &members)).then(|| {
                Point {
                    spec: spec.to_string(),
                    wave: Some(wave),
                    at,
                }
            })
        })
        .collect()
}

fn done_ids(tasks: &Tasks, members: &[TaskGate]) -> Vec<String> {
    members
        .iter()
        .filter(|task| task.status == tasks.status.done)
        .map(|task| task.id.clone())
        .collect()
}

/// A última conclusão da onda fechada; `None` com tarefa aberta ou sem nenhuma concluída.
fn closed_at(tasks: &Tasks, spec: &str, members: &[TaskGate]) -> Option<String> {
    if !members.iter().all(|task| tasks.status.closed(&task.status)) {
        return None;
    }
    done_ids(tasks, members)
        .iter()
        .filter_map(|id| concluded_at(tasks, spec, id))
        .max()
}

/// Onda com commit por fazer ainda não é ponto; erro conta como sobra.
fn pending_commit(harness: &Harness, tasks: &Tasks, spec: &str, members: &[TaskGate]) -> bool {
    has_leftover(harness, tasks, spec, &done_ids(tasks, members)).unwrap_or(true)
}
