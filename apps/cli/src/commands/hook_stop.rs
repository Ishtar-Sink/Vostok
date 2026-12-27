//! Hook Stop do agente: aviso dos commits sem liberação (SPEC-103) e do teto de contexto (SPEC-112).

use std::io::{IsTerminal, Read};

use anyhow::Result;

use crate::commands::commit::{Change, Repo};
use crate::commands::session::{self, switch_notice};
use crate::harness::Harness;

const ADVICE: &str = "Use a skill approve-commit.";

/// Imprime os avisos num só systemMessage; nunca falha nem barra a resposta (RN-09, RNF-05).
pub fn run() -> Result<()> {
    let warnings: Vec<String> = [commits_warning(), ceiling_warning()]
        .into_iter()
        .flatten()
        .collect();
    if !warnings.is_empty() {
        println!(
            "{}",
            serde_json::json!({ "systemMessage": warnings.join("\n") })
        );
    }
    Ok(())
}

/// Aviso do teto; None sem entrada do hook, na sessão de um subagente, sem harness ou sem medida.
fn ceiling_warning() -> Option<String> {
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut input = String::new();
    stdin.read_to_string(&mut input).ok()?;
    let transcript = session::main_transcript(&input)?;
    let harness = Harness::from_current_dir().ok()?;
    switch_notice::ceiling_notice(&harness, &transcript)
}

/// Aviso dos commits pendentes; None sem harness, sem git, sem referência válida, com erro do git ou sem pendência. Nunca grava a referência.
fn commits_warning() -> Option<String> {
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
