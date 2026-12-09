//! Liga cada comando de portão à conferência do escopo do aval e restringe o commit a "Mudar" (SPEC-103, RF-19 a RF-22).

use anyhow::{bail, Result};

use super::{gate, scope};
use crate::cli::Command;
use crate::commands::commit::CommitCommand;
use crate::commands::review;
use crate::commands::task::{ApproveCommand, TaskCommand};
use crate::harness::Harness;

const GATES_WITH_PEDIDO: &str = "task approve approve, task start, task begin e task finish";

/// Confere o comando antes do despacho; só erro de escopo ou de uso do `--pedido` sai daqui.
pub fn guard(harness: &Harness, command: &Command, pedido: Option<&str>) -> Result<()> {
    if pedido.is_some_and(|words| words.trim().is_empty()) {
        bail!("--pedido vazio; escreva as palavras do usuário");
    }
    match command {
        Command::Task(TaskCommand::Approve(ApproveCommand::Approve {
            spec_id,
            task_ids,
            all,
            ..
        })) => {
            let gate_name = "task approve approve";
            if missing(spec_id) {
                return require_ids(harness, spec_id.as_deref(), gate_name);
            }
            let spec = spec_id.as_deref().unwrap_or_default();
            let items = if *all {
                scope::tasks_of(harness, spec)
            } else {
                task_ids.clone()
            };
            gate::check_items(harness, spec, &items, gate_name, pedido)
        }
        Command::Task(TaskCommand::Start {
            spec_id, task_id, ..
        }) => one_task(harness, spec_id, task_id, "task start", pedido),
        Command::Task(TaskCommand::Begin { spec_id, task_id }) => {
            one_task(harness, spec_id, task_id, "task begin", pedido)
        }
        Command::Task(TaskCommand::Finish { spec_id, task_id }) => {
            one_task(harness, spec_id, task_id, "task finish", pedido)
        }
        Command::Commit(CommitCommand::Commit { paths, .. }) => {
            if pedido.is_some() {
                bail!("--pedido não libera arquivos fora de \"Mudar\"");
            }
            check_commit(harness, paths)
        }
        _ if pedido.is_some() => bail!("--pedido só vale em {GATES_WITH_PEDIDO}"),
        _ => Ok(()),
    }
}

fn missing(id: &Option<String>) -> bool {
    id.as_deref().is_none_or(|text| text.trim().is_empty())
}

fn one_task(
    harness: &Harness,
    spec_id: &Option<String>,
    task_id: &Option<String>,
    gate_name: &str,
    pedido: Option<&str>,
) -> Result<()> {
    if missing(spec_id) || missing(task_id) {
        return require_ids(harness, spec_id.as_deref(), gate_name);
    }
    let spec = spec_id.as_deref().unwrap_or_default();
    let items = [task_id.clone().unwrap_or_default()];
    gate::check_items(harness, spec, &items, gate_name, pedido)
}

/// Pares `SPEC/TASK` com aval de tarefa ativo, de todas as specs.
fn avaled_tasks(harness: &Harness) -> Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    for spec in scope::specs_with_tasks(harness) {
        for task in gate::task_avals(harness, &spec)? {
            found.push((spec.clone(), task));
        }
    }
    Ok(found)
}

fn names(pairs: &[(String, String)]) -> String {
    let ids: Vec<String> = pairs
        .iter()
        .map(|(spec, task)| format!("{spec}/{task}"))
        .collect();
    ids.join(", ")
}

/// Sem os IDs o próprio comando recusa pelo uso; sob aval de tarefa o portão não pode ser pulado.
fn require_ids(harness: &Harness, spec_id: Option<&str>, gate_name: &str) -> Result<()> {
    let avaled = avaled_tasks(harness)?;
    if avaled.is_empty() {
        return Ok(());
    }
    let given = spec_id.filter(|text| !text.trim().is_empty());
    if given.is_some_and(|spec| !avaled.iter().any(|(owner, _)| owner == spec)) {
        return Ok(());
    }
    bail!(
        "sob o aval de {}, informe a spec e a tarefa do portão {gate_name}; nada foi alterado",
        names(&avaled)
    )
}

fn is_inside(path: &str, listed: &[String]) -> bool {
    let path = path.trim_start_matches("./");
    listed
        .iter()
        .any(|item| path == item || path.starts_with(&format!("{item}/")))
}

fn check_commit(harness: &Harness, paths: &[String]) -> Result<()> {
    let avaled = avaled_tasks(harness)?;
    if avaled.is_empty() {
        return Ok(());
    }
    let mut listed = Vec::new();
    for (spec, task) in &avaled {
        listed.extend(review::change_paths_of(harness, spec, task)?);
    }
    if paths.is_empty() {
        bail!(
            "sob o aval de {}, informe os caminhos de \"Mudar\" no commit; nada foi commitado",
            names(&avaled)
        );
    }
    let outside: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| !is_inside(path, &listed))
        .collect();
    if outside.is_empty() {
        return Ok(());
    }
    bail!(
        "arquivos fora de \"Mudar\" das tarefas sob aval ({}): {}; nada foi commitado",
        names(&avaled),
        outside.join(", ")
    )
}
