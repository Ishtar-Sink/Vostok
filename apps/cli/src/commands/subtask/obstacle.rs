//! O que impede a tarefa de ser trabalhada agora e o que fazer.

use std::path::Path;

use anyhow::Result;

use super::out::Ids;
use crate::commands::task::{status_of, Tasks};

pub(super) const EXECUTE: &str = "execute: ";

pub(super) struct Obstacle {
    pub(super) problem: String,
    pub(super) fix: String,
}

pub(super) fn find(tasks: &Tasks, file: &Path, ids: &Ids) -> Result<Option<Obstacle>> {
    let Ids { shown, args, .. } = ids;
    let status = status_of(file);
    let found = |problem: String, fix: String| Ok(Some(Obstacle { problem, fix }));
    if status != tasks.status.in_progress {
        let problem = format!("a tarefa {shown} está com status '{status}'");
        return found(problem, way_to_run(tasks, &status, args));
    }
    if !tasks.has_baseline(file)? {
        let problem = format!("o baseline de {shown} não foi coletado");
        return found(problem, format!("{EXECUTE}vostok task baseline {args}"));
    }
    if !tasks.hash_is_current(file)? {
        let problem = format!("a tarefa {shown} tem edição sem registro");
        let fix = format!("{EXECUTE}vostok task adjust record-manual {args}");
        return found(problem, fix);
    }
    Ok(None)
}

/// O que leva a tarefa do status dela até a execução.
fn way_to_run(tasks: &Tasks, status: &str, args: &str) -> String {
    let known = &tasks.status;
    if status == known.approved {
        return format!("{EXECUTE}vostok task start {args}");
    }
    if status == known.queued {
        return format!("{EXECUTE}vostok task begin {args}");
    }
    if status == known.blocked {
        return format!("com a decisão do usuário, {EXECUTE}vostok task resume {args}");
    }
    if status == known.pending {
        return "peça a aprovação ao usuário (skill approve-task)".to_string();
    }
    if [&known.executed, &known.validating, &known.awaiting_review]
        .iter()
        .any(|one| *one == status)
    {
        return "reabra-a com um ajuste (skill adjust-task)".to_string();
    }
    "nada a fazer".to_string()
}
