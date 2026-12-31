//! Liga cada comando de portão à conferência do escopo do aval e restringe o commit a "Mudar" (SPEC-103, RF-19 a RF-22).

use anyhow::{bail, Result};

use super::{gate, scope};
use crate::cli::Command;
use crate::commands::commit::CommitCommand;
use crate::commands::cycle::{
    commit_run, wave_advance, wave_close, CycleCommand, ProposalCommand, WaveCommand,
};
use crate::commands::plan::PlanCommand;
use crate::commands::quick::task_ref;
use crate::commands::review;
use crate::commands::story::StoryCommand;
use crate::commands::task::{ApproveCommand, TaskCommand};
use crate::harness::Harness;

const GATES_WITH_PEDIDO: &str =
    "task approve approve, task start, task begin, task finish, task accept-path, task advance, task wave close, task wave advance, task commit propose, task commit apply, plan extend e story accept";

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
        Command::Task(TaskCommand::Cycle(CycleCommand::AcceptPath { spec, task, .. })) => {
            gate::check_items(
                harness,
                spec,
                std::slice::from_ref(task),
                "task accept-path",
                pedido,
            )
        }
        Command::Task(TaskCommand::Cycle(CycleCommand::Advance { spec, task, .. })) => {
            gate::check_items(
                harness,
                spec,
                std::slice::from_ref(task),
                "task advance",
                pedido,
            )
        }
        Command::Task(TaskCommand::Cycle(CycleCommand::Wave(WaveCommand::Advance {
            spec_id,
            wave,
            ..
        }))) => {
            let items = wave_advance::finalizing_ids(harness, spec_id, *wave);
            gate::check_items(harness, spec_id, &items, "task wave advance", pedido)
        }
        Command::Task(TaskCommand::Cycle(CycleCommand::Wave(WaveCommand::Close {
            spec_id,
            wave,
            ..
        }))) => {
            let items = wave_close::running_ids(harness, spec_id, *wave);
            gate::check_items(harness, spec_id, &items, "task wave close", pedido)
        }
        Command::Task(TaskCommand::Cycle(CycleCommand::Commit(command))) => {
            proposal_gate(harness, command, pedido)
        }
        Command::Commit(CommitCommand::Commit { paths, .. }) => {
            if pedido.is_some() {
                bail!("--pedido não libera arquivos fora de \"Mudar\"");
            }
            check_commit(harness, paths)
        }
        Command::Task(TaskCommand::Cycle(CycleCommand::Promote { .. }))
        | Command::Plan(PlanCommand::Extend { .. })
        | Command::Story(StoryCommand::Accept { .. }) => Ok(()),
        _ if pedido.is_some() => bail!("--pedido só vale em {GATES_WITH_PEDIDO}"),
        _ => Ok(()),
    }
}

/// O `propose` não muda tarefa nem repositório; o `apply` confere as tarefas do commit pedido.
fn proposal_gate(harness: &Harness, command: &ProposalCommand, pedido: Option<&str>) -> Result<()> {
    let ProposalCommand::Apply {
        spec,
        commit,
        versao,
        ..
    } = command
    else {
        return Ok(());
    };
    let items = commit_run::requested_tasks(harness, spec, *commit, versao);
    gate::check_items(harness, spec, &items, "task commit apply", pedido)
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

/// Pares `SPEC/TASK` com aval de tarefa ativo, de todas as specs, e as avulsas.
fn avaled_tasks(harness: &Harness) -> Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    for spec in scope::aval_owners(harness) {
        for task in gate::task_avals(harness, &spec)? {
            found.push((spec.clone(), task));
        }
    }
    Ok(found)
}

fn names(pairs: &[(String, String)]) -> String {
    let ids: Vec<String> = pairs
        .iter()
        .map(|(spec, task)| task_ref::joined(spec, task, "/"))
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

pub(crate) fn is_inside(path: &str, listed: &[String]) -> bool {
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
