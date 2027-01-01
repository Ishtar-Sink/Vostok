//! Aval de tarefa: status, destinos e portões, do `pending` ao `done` e ao commit (SPEC-103, RF-07 a RF-09).

use std::path::PathBuf;

use anyhow::{anyhow, bail, Result};

use super::level::{Destinations, Standing, Step};
use super::record::{Record, Target};
use super::{rule, store};
use crate::changes;
use crate::commands::cycle::advance::finalizing;
use crate::commands::oracle::review::waits_for_user;
use crate::commands::quick::task_ref::{folder_of, is_quick_id, joined};
use crate::commands::quick::PROMOTED_STATUS;
use crate::commands::story::turn::Turn;
use crate::commands::{review, spec, spec_ready, task, task_cancel, task_detail, task_holds};
use crate::harness::Harness;
use crate::support::config_get;

const CYCLE: [&str; 8] = [
    "pending",
    "approved",
    "queued",
    "in_progress",
    "executed",
    "validating",
    "awaiting_review",
    "done",
];
const DESTINATIONS: [&str; 3] = ["approved", "executed", "done"];
const GATES: [(&str, &str); 3] = [
    ("approve-task", "approved"),
    ("execute-task", "executed"),
    ("finish-task", "done"),
];
const ADJUST_GATE: &str = "adjust-task";
const COMMIT_GATE: &str = "approve-commit";

fn status_name(harness: &Harness, key: &str) -> Result<String> {
    config_get(&harness.config_file("tasks.yml"), &format!("status.{key}"))
        .map_err(|_| anyhow!("status.{key} ausente em config/tasks.yml"))
}

fn cycle(harness: &Harness) -> Result<Vec<String>> {
    CYCLE.iter().map(|key| status_name(harness, key)).collect()
}

pub(super) fn task_path(harness: &Harness, spec: &str, task: &str) -> Result<PathBuf> {
    task::init_layout(harness);
    let tasks = harness.path("tasks")?;
    let folder = folder_of(&tasks, spec, task);
    if folder.is_dir() {
        return Ok(folder);
    }
    if is_quick_id(task) {
        bail!("a tarefa avulsa {task} não foi encontrada");
    }
    let single = tasks.join(spec).join(format!("{task}.md"));
    if single.is_file() {
        return Ok(single);
    }
    bail!("a tarefa {task} da {spec} não foi encontrada")
}

pub fn current_status(harness: &Harness, spec: &str, task: &str) -> Result<String> {
    Ok(task::status_of(&task_path(harness, spec, task)?))
}

/// Arquivos de "Mudar" da tarefa que o git ainda mostra como mudados.
pub(super) fn pending_commit(harness: &Harness, spec: &str, task: &str) -> Result<Vec<String>> {
    let paths = review::change_paths_of(harness, spec, task)?;
    let dirty = changes::dirty_files(&harness.path("root")?)?;
    Ok(paths
        .into_iter()
        .filter(|path| dirty.iter().any(|(file, _)| file == path))
        .collect())
}

fn position(cycle: &[String], status: &str, what: &str) -> Result<usize> {
    cycle
        .iter()
        .position(|name| name == status)
        .ok_or_else(|| anyhow!("{what}"))
}

fn ate_position(harness: &Harness, spec: &str, task: &str, ate: &str) -> Result<usize> {
    let id = joined(spec, task, "/");
    let what = format!("o ate {ate} do aval de {id} não é status de tarefa");
    position(&cycle(harness)?, ate, &what)
}

/// O status da tarefa já chegou ao `ate` ou passou dele.
pub(crate) fn reached(harness: &Harness, status: &str, ate: &str) -> Result<bool> {
    let cycle = cycle(harness)?;
    let at = |name: &str| position(&cycle, name, &format!("{name} não é status de tarefa"));
    Ok(at(status)? >= at(ate)?)
}

/// Motivo de o aval ter terminado pelo status da tarefa, ou `None` se ele segue.
fn ended(
    harness: &Harness,
    spec: &str,
    task: &str,
    status: &str,
    ate: &str,
) -> Result<Option<String>> {
    if status == task_cancel::cancelled_status(harness) {
        return Ok(Some(format!("a {task} foi cancelada")));
    }
    if status == PROMOTED_STATUS {
        return Ok(Some(format!("a {task} foi promovida")));
    }
    let cycle = cycle(harness)?;
    let Some(at) = cycle.iter().position(|name| name == status) else {
        return Ok(None);
    };
    if at < ate_position(harness, spec, task, ate)? {
        return Ok(None);
    }
    let done = status_name(harness, "done")?;
    if status == done && ate == done && !pending_commit(harness, spec, task)?.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("a {task} chegou a {status}")))
}

pub fn standing(harness: &Harness, spec_id: &str, task: &str) -> Result<Standing> {
    let target = Target::Task {
        spec: spec_id.into(),
        task: task.into(),
    };
    let Some(record) = store::load(harness, &target)? else {
        return Ok(Standing::Missing);
    };
    if record.is_revoked() {
        return Ok(Standing::Revoked);
    }
    let status = current_status(harness, spec_id, task)?;
    if let Some(reason) = ended(harness, spec_id, task, &status, &record.ate)? {
        return Ok(Standing::Ended(reason));
    }
    standing_of(harness, spec_id, &record)
}

/// Situação do aval que não terminou nem foi revogado: a regra e o limite de decisões da spec.
pub(super) fn standing_of(harness: &Harness, spec_id: &str, record: &Record) -> Result<Standing> {
    if !rule::matches(harness, &record.regra) {
        return Ok(Standing::RuleChanged);
    }
    let limit = spec::max_decisions(harness)?;
    let used = spec::decisions_count(harness, spec_id, &record.data) as u64;
    Ok(if limit > 0 && used >= limit {
        Standing::LimitReached
    } else {
        Standing::Active
    })
}

fn gate(skill: &str, spec: &str, task: &str, reason: String) -> Step {
    Step::Gate {
        next: format!("{skill} {}", joined(spec, task, " ")),
        reason,
    }
}

/// Chave de `status.*` do status da tarefa, entre as do ciclo e `blocked`.
fn key_of(harness: &Harness, status: &str) -> Result<Option<&'static str>> {
    for key in CYCLE.iter().chain(["blocked"].iter()) {
        if status_name(harness, key)? == status {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

fn detail_step(harness: &Harness, spec: &str, task: &str) -> Result<Option<Step>> {
    let path = task_path(harness, spec, task)?;
    let pending = status_name(harness, "pending")?;
    if !task_detail::is_to_detail(&path, &pending) {
        return Ok(None);
    }
    let dir = harness.path("tasks")?.join(spec);
    let open = task_detail::open_dependencies(&dir, &path, harness);
    if open.is_empty() {
        let reason = format!("a {task} ainda está a detalhar");
        return Ok(Some(gate(ADJUST_GATE, spec, task, reason)));
    }
    let listed: Vec<String> = open
        .iter()
        .map(|(id, status)| format!("{id} ({status})"))
        .collect();
    Ok(Some(Step::Stop(format!(
        "a {task} espera as dependências: {}",
        listed.join(", ")
    ))))
}

fn done_step(harness: &Harness, spec: &str, task: &str) -> Result<Step> {
    let files = pending_commit(harness, spec, task)?;
    if files.is_empty() {
        return Ok(Step::Stop(format!(
            "a {task} está em done; nada a avançar sozinho"
        )));
    }
    let reason = format!(
        "a {task} terminou com arquivos sem commit: {}",
        files.join(", ")
    );
    Ok(gate(COMMIT_GATE, spec, task, reason))
}

/// Parada da conferência; a tarefa do fluxo novo diz quais evidências faltam.
fn review_stop(harness: &Harness, spec: &str, task: &str) -> Result<Step> {
    let reason = format!("a {task} espera a conferência das evidências pelo usuário");
    if !task_holds::is_new_flow(harness, spec, task)? {
        return Ok(Step::Stop(reason));
    }
    let prints = task_holds::pending_prints(harness, spec, task)?;
    Ok(Step::Stop(match prints.is_empty() {
        true => reason,
        false => format!("{reason}: {}", prints.join(", ")),
    }))
}

/// A tarefa em execução espera a correção de uma evidência recusada pelo usuário.
fn refused(harness: &Harness, spec: &str, task: &str) -> Result<bool> {
    let tasks = task::Tasks::new(harness.clone())?;
    Ok(finalizing(&tasks, &task_path(harness, spec, task)?))
}

/// A tarefa parada fora da vez espera a história dela, mesmo com aval próprio.
fn turn_stop(harness: &Harness, spec: &str, task: &str) -> Result<Option<Step>> {
    let turn = Turn::load(harness, spec)?;
    if turn.takes(task) {
        return Ok(None);
    }
    let stop = |reason| Step::Stop(format!("a {task} não começa agora: {reason}"));
    Ok(turn.outside(task).map(stop))
}

pub fn next(harness: &Harness, spec_id: &str, task: &str) -> Result<Step> {
    let state = standing(harness, spec_id, task)?;
    if state != Standing::Active {
        return Ok(Step::Stop(state.reason(&joined(spec_id, task, "/"))));
    }
    let status = current_status(harness, spec_id, task)?;
    let reason = format!("a {task} está em {status}");
    let skill = |name: &str| gate(name, spec_id, task, reason.clone());
    let tasks = task::Tasks::new(harness.clone())?;
    if waits_for_user(&tasks, &task_path(harness, spec_id, task)?)? {
        return review_stop(harness, spec_id, task);
    }
    if let Some(stop) = turn_stop(harness, spec_id, task)? {
        return Ok(stop);
    }
    let step = match key_of(harness, &status)? {
        Some("blocked") => Step::Stop(format!("a {task} está bloqueada; a decisão é do usuário")),
        Some("pending") => match detail_step(harness, spec_id, task)? {
            Some(step) => step,
            None => skill("approve-task"),
        },
        Some("approved") => match task_holds::file_hold(harness, spec_id, task)? {
            Some(hold) => Step::Stop(format!("a {task} {}", hold.reason())),
            None => skill("execute-task"),
        },
        Some("queued") => skill("execute-task"),
        Some("in_progress") if refused(harness, spec_id, task)? => {
            spec_ready::correction_gate(&joined(spec_id, task, " "), task).into()
        }
        Some("in_progress") => {
            Step::Stop(format!("a {task} está em {status}; nada a avançar sozinho"))
        }
        Some("executed" | "validating" | "awaiting_review") => skill("finish-task"),
        Some(_) => done_step(harness, spec_id, task)?,
        None => Step::Stop(format!("a {task} tem status desconhecido: \"{status}\"")),
    };
    Ok(step)
}

pub fn destinations(harness: &Harness, spec_id: &str, task: &str) -> Result<Destinations> {
    let cycle = cycle(harness)?;
    let status = current_status(harness, spec_id, task)?;
    let current = position(
        &cycle,
        &status,
        &format!("a {task} está em {status}, fora do ciclo da tarefa"),
    )?;
    let mut accepted = Vec::new();
    for key in DESTINATIONS {
        let name = status_name(harness, key)?;
        if position(&cycle, &name, "destino fora do ciclo")? > current {
            accepted.push(name);
        }
    }
    let executed = status_name(harness, "executed")?;
    Ok(Destinations {
        alternative: accepted.contains(&executed).then_some(executed),
        suggested: status_name(harness, "done")?,
        accepted,
    })
}

pub fn planned_gates(
    harness: &Harness,
    spec_id: &str,
    task: &str,
    ate: &str,
) -> Result<Vec<String>> {
    let cycle = cycle(harness)?;
    let status = current_status(harness, spec_id, task)?;
    let from = position(
        &cycle,
        &status,
        &format!("a {task} está em {status}, fora do ciclo da tarefa"),
    )?;
    let until = ate_position(harness, spec_id, task, ate)?;
    let mut gates = Vec::new();
    let pending = status_name(harness, "pending")?;
    if task_detail::is_to_detail(&task_path(harness, spec_id, task)?, &pending) {
        gates.push(ADJUST_GATE.to_string());
    }
    for (skill, arrival) in GATES {
        let at = ate_position(harness, spec_id, task, &status_name(harness, arrival)?)?;
        if at > from && at <= until {
            gates.push(skill.to_string());
        }
    }
    if ate == status_name(harness, "done")? {
        gates.push(COMMIT_GATE.to_string());
    }
    Ok(gates)
}
