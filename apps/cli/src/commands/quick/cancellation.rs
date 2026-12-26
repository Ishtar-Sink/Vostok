//! vostok task cancel da tarefa avulsa (SPEC-108, RF-10).

use anyhow::{anyhow, bail, Result};

use crate::commands::quick::{task_ref, PROMOTED_STATUS};
use crate::commands::task::{status_of, Tasks};
use crate::commands::{task_cancel, task_cancel_rollback};

/// Confere tudo antes de gravar: uma recusa não muda nenhum arquivo.
pub(crate) fn run(tasks: &Tasks, id: &str, task_ids: &[String], reason: &str) -> Result<()> {
    for other in task_ids {
        task_ref::check_pair(id, other)?;
    }
    let file = tasks
        .find_task(id, id)
        .map_err(|error| anyhow!("{error}; nada foi alterado"))?;
    let status = status_of(&file);
    if status == PROMOTED_STATUS || tasks.status.closed(&status) {
        bail!("a {id} está {status}; tarefa concluída, cancelada ou promovida não é cancelada; nada foi alterado");
    }
    task_cancel_rollback::refuse_dirty(tasks, id, std::slice::from_ref(&file))?;
    task_cancel::write_cancelled(tasks, &file, reason)?;
    println!(
        "Tarefa avulsa {id} cancelada (status '{}').",
        tasks.status.cancelled
    );
    Ok(())
}
