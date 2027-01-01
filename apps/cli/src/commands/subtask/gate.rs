//! Trava da tarefa com subtarefa em aberto: nem verificação, nem evidência, nem fim (SPEC-116, RF-09).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::out::{self, Ids};
use super::status::TaskStage;
use super::store;
use crate::commands::task::{status_of, Tasks};

const NAME: &str = "subtarefas";

/// Nome, detalhe e próximo comando, como os impedimentos do `finish`.
pub(crate) type Problem = (&'static str, String, String);

/// A subtarefa que falta; `ids` é a spec e a tarefa. `None` sem lista ou com tudo feito.
pub(crate) fn problem(tasks: &Tasks, file: &Path, ids: (&str, &str)) -> Result<Option<Problem>> {
    let items = store::load(file)?;
    let next = out::next_command(&items, &Ids::new(ids.0, ids.1));
    let stage = TaskStage::read(tasks, file);
    Ok(out::open_detail(&items, stage)
        .zip(next)
        .map(|(detail, next)| (NAME, detail, next)))
}

fn require_closed(tasks: &Tasks, file: &Path, ids: (&str, &str)) -> Result<()> {
    if let Some((_, detail, next)) = problem(tasks, file, ids)? {
        let shown = Ids::new(ids.0, ids.1).shown;
        bail!("a tarefa {shown} tem subtarefa em aberto: {detail}; execute: {next}");
    }
    Ok(())
}

/// A tarefa que pode ser verificada agora: em andamento e sem subtarefa em aberto.
pub(crate) fn ready(tasks: &Tasks, spec: &str, task: &str) -> Result<PathBuf> {
    let file = tasks.find_task(spec, task)?;
    tasks.require_running(&file, task)?;
    require_closed(tasks, &file, (spec, task))?;
    Ok(file)
}

/// Só a tarefa em execução é conferida: as outras recusas são de quem chama.
pub(crate) fn find_closed(tasks: &Tasks, spec: &str, task: &str) -> Result<PathBuf> {
    let file = tasks.find_task(spec, task)?;
    if status_of(&file) == tasks.status.in_progress {
        require_closed(tasks, &file, (spec, task))?;
    }
    Ok(file)
}
