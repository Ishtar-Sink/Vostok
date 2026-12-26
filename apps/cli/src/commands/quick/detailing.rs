//! Detalhamento da avulsa: Pedido e Pronto quando, o hash e os sinais de promoção (SPEC-108, RF-04, RF-05).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::cycle;
use crate::commands::quick::{document, task_ref};
use crate::commands::task::{status_of, EvidenceNames, Tasks};
use crate::commands::task_detail;

const SIGNALS: [&str; 3] = [
    "mais de um dia de trabalho",
    "mais de um grupo de arquivos",
    "decisão de produto em aberto",
];

pub(crate) fn check_task_id(tasks: &Tasks, spec: &str, id: &str) -> Result<()> {
    if task_ref::check_pair(spec, id)? {
        return Ok(());
    }
    tasks.check_task_id(id)
}

/// Problemas da tarefa; na avulsa, também os de "Pedido" e "Pronto quando".
fn errors_of(tasks: &Tasks, spec: &str, file: &Path, names: EvidenceNames) -> Result<Vec<String>> {
    let mut errors = tasks.errors_of(spec, file, names)?;
    if task_ref::is_quick_folder(file) {
        errors.extend(document::section_errors(file));
    }
    Ok(errors)
}

/// Problemas que impedem a aprovação da tarefa, com a conferência estrita dos nomes de evidência.
pub(crate) fn approval_errors(tasks: &Tasks, spec: &str, file: &Path) -> Result<Vec<String>> {
    errors_of(tasks, spec, file, EvidenceNames::Strict)
}

fn quick_file(tasks: &Tasks, id: &str, task_ids: &[String]) -> Result<PathBuf> {
    for other in task_ids {
        task_ref::check_pair(id, other)?;
    }
    tasks.find_task(id, id)
}

/// `vostok task detail validate QT-NNN`. Só a pendente registra o hash: depois da aprovação, ele é
/// o que o usuário aprovou.
pub(crate) fn validate(tasks: &Tasks, id: &str, task_ids: &[String]) -> Result<()> {
    accept(tasks, id, &quick_file(tasks, id, task_ids)?)
}

/// `vostok task detail record QT-NNN`: o `validate`, restrito à pendente.
pub(crate) fn record(tasks: &Tasks, id: &str, task_ids: &[String], early: bool) -> Result<()> {
    if early {
        bail!("{id} é uma tarefa avulsa e não tem dependências; rode sem --antecipado");
    }
    let file = quick_file(tasks, id, task_ids)?;
    let status = status_of(&file);
    let expected = &tasks.status.pending;
    if status != *expected {
        bail!("nenhum detalhamento registrado:\n{id}: status '{status}'; só tarefas '{expected}' são detalhadas");
    }
    accept(tasks, id, &file)
}

fn accept(tasks: &Tasks, id: &str, file: &Path) -> Result<()> {
    let errors = errors_of(tasks, id, file, EvidenceNames::Normalizable)?;
    if !errors.is_empty() {
        bail!("a tarefa {id} tem problemas:\n{}", errors.join("\n"));
    }
    let pending = status_of(file) == tasks.status.pending;
    if pending {
        task_detail::record_one(tasks, id, file)?;
    }
    println!("Tarefas válidas: {id}");
    println!("Sinais de promoção de {id} (confira cada um com o usuário):");
    for signal in SIGNALS {
        println!("- {signal}");
    }
    if pending {
        cycle::announce(&format!(
            "confira os sinais com o usuário e, para seguir, rode vostok task approve approve {id}"
        ));
    }
    Ok(())
}
