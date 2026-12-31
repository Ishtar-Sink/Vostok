//! O que segura uma tarefa do fluxo novo: arquivo em comum com outra em andamento e prints a
//! conferir (SPEC-130, RF-25 e RF-27).

use anyhow::Result;

use super::autonomy::gate_command::is_inside;
use super::oracle::review;
use super::quick::task_ref::is_quick_id;
use super::review::change_paths_of;
use super::spec::{spec_tasks, TaskGate};
use super::story::turn::Turn;
use super::task::Tasks;
use super::task_detail::{is_to_detail, open_dependencies};
use super::task_flow::is_lean;
use crate::harness::Harness;

/// Tarefa que muda um arquivo da que quer começar.
pub(crate) struct Hold {
    pub task: String,
    pub path: String,
    /// Só anda depois que o usuário conferir as evidências da outra.
    pub awaiting: bool,
}

impl Hold {
    pub(crate) fn reason(&self) -> String {
        format!("espera {}, que muda `{}`", self.task, self.path)
    }
}

pub(crate) fn is_new_flow(harness: &Harness, spec_id: &str, task_id: &str) -> Result<bool> {
    let tasks = Tasks::new(harness.clone())?;
    is_lean(&tasks.tasks_root.join(spec_id).join(task_id))
}

/// Fechamentos da tarefa que ainda estão abertos.
pub(crate) fn has_open_closers(tasks: &Tasks, all: &[TaskGate], task: &TaskGate) -> bool {
    task.closes_after.iter().any(|id| {
        !all.iter()
            .any(|other| &other.id == id && tasks.status.closed(&other.status))
    })
}

/// A outra tarefa está em andamento ou em preparo pronto, e por isso prende quem divide arquivo.
fn holds(tasks: &Tasks, spec_id: &str, all: &[TaskGate], other: &TaskGate, wave: usize) -> bool {
    let known = &tasks.status;
    let status = &other.status;
    if [&known.in_progress, &known.queued, &known.awaiting_review].contains(&status) {
        return true;
    }
    if [&known.executed, &known.validating].contains(&status) {
        return !has_open_closers(tasks, all, other);
    }
    let dir = tasks.tasks_root.join(spec_id);
    let file = dir.join(&other.id);
    other.wave <= wave
        && is_to_detail(&file, &known.pending)
        && open_dependencies(&dir, &file, &tasks.harness).is_empty()
}

fn shared_path(own: &[String], others: &[String]) -> Option<String> {
    own.iter()
        .find(|path| {
            is_inside(path, others)
                || others
                    .iter()
                    .any(|other| is_inside(other, std::slice::from_ref(path)))
        })
        .cloned()
}

/// Tarefa que segura esta por um arquivo em comum. A que não depende do usuário vem antes, porque
/// é ela que diz se a espera anda sozinha.
pub(crate) fn file_hold(harness: &Harness, spec_id: &str, task_id: &str) -> Result<Option<Hold>> {
    if is_quick_id(task_id) || !is_new_flow(harness, spec_id, task_id)? {
        return Ok(None);
    }
    let tasks = Tasks::new(harness.clone())?;
    let all = spec_tasks(harness, spec_id)?;
    let Some(wave) = all.iter().find(|task| task.id == task_id).map(|t| t.wave) else {
        return Ok(None);
    };
    let own = change_paths_of(harness, spec_id, task_id)?;
    let turn = Turn::load(harness, spec_id)?;
    let mut awaiting = None;
    for other in all.iter().filter(|other| other.id != task_id) {
        if !turn.takes(&other.id) || !holds(&tasks, spec_id, &all, other, wave) {
            continue;
        }
        let Some(path) = shared_path(&own, &change_paths_of(harness, spec_id, &other.id)?) else {
            continue;
        };
        let hold = Hold {
            task: other.id.clone(),
            path,
            awaiting: review::waits_for_user(&tasks, &tasks.task_file(spec_id, &other.id))?,
        };
        if !hold.awaiting {
            return Ok(Some(hold));
        }
        awaiting.get_or_insert(hold);
    }
    Ok(awaiting)
}

/// O que o usuário ainda precisa conferir: `EV-NN arquivo` de cada evidência ou, na tarefa marcada
/// sob o aval, um item só com o motivo de cada uma.
pub(crate) fn pending_prints(
    harness: &Harness,
    spec_id: &str,
    task_id: &str,
) -> Result<Vec<String>> {
    let tasks = Tasks::new(harness.clone())?;
    let file = tasks.find_task(spec_id, task_id)?;
    match review::pending(&tasks, &file)? {
        Some(pending) => Ok(pending
            .is_for_user()
            .then(|| pending.listed())
            .into_iter()
            .collect()),
        None => tasks.to_review(&file),
    }
}
