//! Os commits da proposta e o que os bloqueia, inclusive tarefa aberta de fora da spec (SPEC-112, CB-08).

use anyhow::{Context as _, Result};
use serde_json::Value;

use super::run_gates::Context;
use super::scope;
use crate::commands::autonomy::gate_command;
use crate::commands::cycle::commit_plan::ACCEPTED_KEY;
use crate::commands::quick::commit::open_files;
use crate::commands::review::change_paths_of;
use crate::commands::task::status_of;
use crate::commands::task_detail::id_list;

const BLOCKED: &str = "bloqueada";

pub(super) struct Proposed {
    pub number: u64,
    pub tasks: Vec<String>,
    files: Vec<String>,
}

pub(super) fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

pub(super) fn items_of(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

pub(super) fn commits_of(proposal: &Value) -> Vec<Proposed> {
    items_of(&proposal["commits"])
        .map(|commit| Proposed {
            number: commit["numero"].as_u64().unwrap_or_default(),
            tasks: items_of(&commit["tarefas"]).map(text_of).collect(),
            files: items_of(&commit["arquivos"]).map(text_of).collect(),
        })
        .collect()
}

/// Motivos dos grupos que a própria proposta já bloqueou.
pub(super) fn blocked_reasons(proposal: &Value) -> Vec<String> {
    let mut reasons: Vec<String> = Vec::new();
    for task in items_of(&proposal["tarefas"]) {
        let reason = text_of(&task["motivo"]);
        if task["resultado"] == BLOCKED && !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    reasons
}

/// Tarefas abertas das outras specs, como `SPEC/TASK`, e as avulsas, com os arquivos que cada uma mudou.
fn open_elsewhere(context: &Context, spec: &str) -> Result<Vec<(String, Vec<String>)>> {
    let (harness, tasks) = (context.harness, context.tasks);
    let mut found = Vec::new();
    let others = scope::aval_owners(harness)
        .into_iter()
        .filter(|owner| owner != spec);
    for owner in others {
        for name in scope::tasks_of(harness, &owner) {
            let file = tasks.task_file(&owner, &name);
            if tasks.status.closed(&status_of(&file)) {
                continue;
            }
            let id = if owner == name {
                name.clone()
            } else {
                format!("{owner}/{name}")
            };
            let paths = own_files(context, &owner, &name)
                .with_context(|| format!("não foi possível ler a {id}; o commit não foi feito"))?;
            found.push((id, paths));
        }
    }
    Ok(found)
}

/// Arquivos mudados que a tarefa lista. O relatório traz tudo o que mudou desde o baseline dela, e
/// uma tarefa antiga e parada reclamaria os arquivos de todas as outras.
fn own_files(context: &Context, owner: &str, name: &str) -> Result<Vec<String>> {
    let file = context.tasks.task_file(owner, name);
    let mut changed = open_files(context.harness, owner, name, &file)?;
    if changed.is_empty() {
        return Ok(changed);
    }
    let mut listed: Vec<String> = change_paths_of(context.harness, owner, name)?
        .iter()
        .map(|path| path.trim_end_matches('/').to_string())
        .collect();
    listed.extend(id_list(&file, ACCEPTED_KEY));
    changed.retain(|path| gate_command::is_inside(path, &listed));
    Ok(changed)
}

/// Separa os commits livres dos que têm arquivo mudado por tarefa aberta de outra spec.
pub(super) fn split(
    context: &Context,
    spec: &str,
    commits: Vec<Proposed>,
) -> Result<(Vec<Proposed>, Vec<String>)> {
    let open = open_elsewhere(context, spec)?;
    let (mut free, mut reasons) = (Vec::new(), Vec::new());
    for commit in commits {
        let blocker = commit.files.iter().find_map(|file| {
            let (task, _) = open.iter().find(|(_, paths)| paths.contains(file))?;
            Some(format!("{file} também mudado pela {task}, ainda aberta"))
        });
        match blocker {
            Some(reason) => reasons.push(reason),
            None => free.push(commit),
        }
    }
    Ok((free, reasons))
}
