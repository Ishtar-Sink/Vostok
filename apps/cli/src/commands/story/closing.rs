//! Quando a spec está pronta (SPEC-115, RF-23): todas as tarefas fechadas e, com histórias, todas
//! aceitas ou canceladas.

use anyhow::Result;

use crate::commands::task::{status_of, task_entries, task_id_of, Tasks};
use crate::commands::task_cancel::{mark_implemented, refined_spec, spec_delivered};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

use super::state::{Board, State};

pub(crate) enum Closing {
    /// As tarefas ainda abertas; vazia quando todas foram canceladas.
    OpenTasks(Vec<String>),
    /// As histórias à espera do aceite, na ordem do mapa.
    Waiting(Vec<String>),
    /// O nome do status gravado na spec.
    Implemented(String),
}

/// Marca a spec como pronta quando nada mais falta; senão, diz o que falta.
pub(crate) fn settle(tasks: &Tasks, spec_id: &str) -> Result<Closing> {
    let status = &tasks.status;
    let entries = task_entries(&tasks.tasks_root.join(spec_id))?;
    let statuses: Vec<String> = entries.iter().map(|file| status_of(file)).collect();
    if !spec_delivered(&statuses, &status.done, &status.cancelled) {
        let open = entries.iter().zip(&statuses);
        let open = open.filter(|(_, own)| !status.closed(own));
        return Ok(Closing::OpenTasks(
            open.map(|(file, _)| task_id_of(file)).collect(),
        ));
    }
    if let Some(board) = Board::read(tasks, spec_id)? {
        let waiting = waiting_stories(&board);
        if !waiting.is_empty() {
            return Ok(Closing::Waiting(waiting));
        }
        if let Some(implemented) = already_implemented(&tasks.harness, spec_id)? {
            return Ok(Closing::Implemented(implemented));
        }
    }
    mark_implemented(&tasks.harness, spec_id).map(Closing::Implemented)
}

fn waiting_stories(board: &Board) -> Vec<String> {
    board
        .stories
        .iter()
        .filter(|story| !matches!(story.state, State::Accepted | State::Cancelled))
        .map(|story| story.record.id.clone())
        .collect()
}

fn already_implemented(harness: &Harness, spec_id: &str) -> Result<Option<String>> {
    let implemented = config_get(&harness.config_file("specs.yml"), "status.implemented")?;
    let Some(spec) = refined_spec(harness, spec_id)? else {
        return Ok(None);
    };
    let is_implemented = frontmatter_get(&spec, "status").is_ok_and(|own| own == implemented);
    Ok(is_implemented.then_some(implemented))
}
