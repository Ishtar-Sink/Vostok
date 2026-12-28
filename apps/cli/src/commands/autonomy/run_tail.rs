//! O commit que sobra quando o aval terminou no destino, antes do próximo portão (SPEC-112, RN-02).

use std::fs;

use anyhow::Result;

use super::level::Standing;
use super::record::{Record, Target};
use super::run_commit::Batch;
use super::run_gates::Context;
use super::run_out::Finish;
use super::run_stops::reached_destination;
use super::{level_spec, rule, scope, store};
use crate::changes;
use crate::commands::cycle::commit_plan::{self, Selection};
use crate::commands::cycle::outcome::StopKind;
use crate::commands::project;
use crate::commands::review::change_paths_of;
use crate::commands::spec::{self, Specs};
use crate::commands::task::{is_task_folder, layout, status_of};

const USER_STEP: &str = "mostrar o que falta commitar ao usuário e pedir a decisão dele";
const RULE_CHANGED: &str = "a regra de confiança mudou desde o aval; o commit fica com o usuário";

pub(super) enum Tail {
    Commit(Batch),
    Halt(Finish),
}

/// A primeira spec do aval com o destino alcançado e commit pendente.
pub(super) fn pending(context: &Context) -> Result<Option<Tail>> {
    for spec in candidates(context)? {
        if let Some(tail) = pending_of(context, &spec)? {
            return Ok(Some(tail));
        }
    }
    Ok(None)
}

/// No aval de tarefa e de avulsa não há candidata: o aval segue ativo com arquivo pendente.
fn candidates(context: &Context) -> Result<Vec<String>> {
    match context.target {
        Target::Task { .. } => Ok(Vec::new()),
        Target::Spec(id) => Ok(vec![id.clone()]),
        Target::Project(id) => {
            let mut found = Vec::new();
            for child in project::children(context.harness, id)? {
                let record = store::load(context.harness, &Target::Spec(child.id.clone()))?;
                if record.and_then(|record| record.pai).as_ref() == Some(id) {
                    found.push(child.id);
                }
            }
            Ok(found)
        }
    }
}

/// O aval da spec que chegou ao destino, com `ate` em `implemented` ou depois.
fn ended_record(context: &Context, spec: &str) -> Result<Option<Record>> {
    let target = Target::Spec(spec.to_string());
    if !reached_destination(context, &target)? {
        return Ok(None);
    }
    let Some(record) = store::load(context.harness, &target)? else {
        return Ok(None);
    };
    let specs = Specs {
        harness: context.harness.clone(),
    };
    let cycle = spec::lifecycle(&specs)?;
    let implemented = specs.status("implemented")?;
    Ok(level_spec::reached(&cycle, &record.ate, &implemented)?.then_some(record))
}

/// Concluídas desde a data do aval.
fn covered(context: &Context, spec: &str, since: &str) -> Vec<String> {
    let concluded = |name: &String| {
        let file = context.tasks.task_file(spec, name);
        if status_of(&file) != context.tasks.status.done {
            return false;
        }
        let record = match is_task_folder(&file) {
            true => file.join(&layout().record),
            false => file,
        };
        let text = fs::read_to_string(record).unwrap_or_default();
        commit_plan::conclusion_time(&text).is_some_and(|date| date.as_str() >= since)
    };
    let mut names = scope::tasks_of(context.harness, spec);
    names.retain(concluded);
    names
}

/// Há commit ou bloqueio na proposta, ou arquivo mudado de tarefa em arquivo único.
fn has_leftover(context: &Context, spec: &str, ids: &[String]) -> Result<bool> {
    let Ok(dirty) = changes::dirty_files(&context.harness.path("root")?) else {
        return Ok(false);
    };
    let selection = Selection {
        tasks: ids.to_vec(),
        wave: None,
    };
    let plan = commit_plan::plan(context.harness, spec, &selection)?;
    if !plan.commits.is_empty() || !plan.blocked.is_empty() {
        return Ok(true);
    }
    for id in ids {
        if is_task_folder(&context.tasks.task_file(spec, id)) {
            continue;
        }
        let paths = change_paths_of(context.harness, spec, id)?;
        if dirty.iter().any(|(path, _)| paths.contains(path)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Conferência antes de cada commit: o aval terminado ainda o cobre?
pub(super) fn withdrawn(context: &Context, spec: &str) -> Result<Option<Finish>> {
    let reason = match ended_record(context, spec)? {
        Some(record) => refusal(context, &record)?,
        None => Some(format!(
            "o aval da {spec} não vale mais; o commit fica com o usuário"
        )),
    };
    Ok(reason.map(|reason| context.stop(StopKind::User, reason, USER_STEP)))
}

/// Por que o commit que sobra não sai sob o aval.
fn refusal(context: &Context, record: &Record) -> Result<Option<String>> {
    if !rule::matches(context.harness, &record.regra) {
        return Ok(Some(RULE_CHANGED.to_string()));
    }
    let Some(parent) = &record.pai else {
        return Ok(None);
    };
    let target = scope::resolve(context.harness, parent)?;
    let standing = scope::effective_standing(context.harness, &target)?;
    if standing == Standing::Active || reached_destination(context, &target)? {
        return Ok(None);
    }
    Ok(Some(format!(
        "o aval do {parent} não chegou ao destino; o commit fica com o usuário"
    )))
}

fn pending_of(context: &Context, spec: &str) -> Result<Option<Tail>> {
    let Some(record) = ended_record(context, spec)? else {
        return Ok(None);
    };
    // Seleção vazia significaria todas as tarefas.
    let ids = covered(context, spec, &record.data);
    if ids.is_empty() || !has_leftover(context, spec, &ids)? {
        return Ok(None);
    }
    if let Some(finish) = withdrawn(context, spec)? {
        return Ok(Some(Tail::Halt(finish)));
    }
    let batch = Batch {
        spec: spec.to_string(),
        selection: Selection {
            tasks: ids.clone(),
            wave: None,
        },
        after_end: Some(ids),
    };
    Ok(Some(Tail::Commit(batch)))
}
