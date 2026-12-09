//! Hook Stop do agente: aviso dos commits sem liberação (SPEC-103, TASK-06).

use anyhow::Result;

use crate::commands::commit::{Change, Repo};
use crate::harness::Harness;

const ADVICE: &str = "Use a skill approve-commit.";

/// Imprime o aviso dos commits sem liberação como systemMessage; nunca falha nem barra a resposta (RN-09, RNF-05).
pub fn run() -> Result<()> {
    if let Some(text) = warning() {
        println!("{}", serde_json::json!({ "systemMessage": text }));
    }
    Ok(())
}

/// Aviso dos commits pendentes; None sem harness, sem git, sem referência válida, com erro do git ou sem pendência. Nunca grava a referência.
fn warning() -> Option<String> {
    let harness = Harness::from_current_dir().ok()?;
    let repo = Repo::open(&harness).ok()?;
    if !repo.has_git() || !repo.ack.is_file() || !repo.ack_errors().ok()?.is_empty() {
        return None;
    }
    let changes = repo.changes().ok()?;
    if changes.is_empty() {
        return None;
    }
    let items: Option<Vec<String>> = changes
        .iter()
        .map(|change| describe(&repo, change))
        .collect();
    Some(format!(
        "Aviso: commits sem liberação: {}. {ADVICE}",
        items?.join(", ")
    ))
}

fn describe(repo: &Repo, change: &Change) -> Option<String> {
    let line = repo
        .query(&["log", "-1", "--format=%h %s", change.hash()])
        .ok()?;
    Some(match change {
        Change::New(_) => line,
        Change::Removed(_) => format!("{line} (removido)"),
    })
}
