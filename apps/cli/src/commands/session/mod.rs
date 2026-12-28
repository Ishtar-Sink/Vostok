//! Sessão principal do agente: a transcrição dela e o aviso de troca de sessão (SPEC-112).

pub mod context_size;
pub mod switch_notice;
pub mod switch_points;
pub mod where_you_were;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::commands::hook_commit::simple_commands;
use crate::harness::Harness;

const STATE_DIR: &str = "session";
const TRANSCRIPT_FILE: &str = "transcript";

/// Comandos que abrem um trabalho longo, em que a transcrição da sessão precisa ser medida.
const MEASURED: [[&str; 2]; 2] = [["conduct", "run"], ["finalize", "archive"]];

pub(crate) fn state_dir(harness: &Harness) -> Result<PathBuf> {
    Ok(harness.path("state")?.join(STATE_DIR))
}

/// Transcrição da sessão principal na entrada de um hook; `None` para subagente ou sem caminho.
pub fn main_transcript(input: &str) -> Option<PathBuf> {
    let value: Value = serde_json::from_str(input).ok()?;
    if value.get("agent_id").is_some() {
        return None;
    }
    value["transcript_path"]
        .as_str()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn measures_context(command: &str) -> bool {
    simple_commands(command).iter().any(|simple| {
        let mut words = simple
            .words
            .iter()
            .skip_while(|word| word.contains('=') && !word.starts_with('-'));
        let program = words.next().and_then(|word| word.rsplit('/').next());
        let subcommand: Vec<&str> = words.take(2).map(String::as_str).collect();
        program == Some("vostok") && MEASURED.iter().any(|pair| subcommand == pair)
    })
}

/// Anota a transcrição principal quando o Bash vai rodar um comando medido; nunca escreve no stdout.
pub fn note_transcript(input: &str) {
    let Some(transcript) = main_transcript(input) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<Value>(input) else {
        return;
    };
    let command = value["tool_input"]["command"].as_str().unwrap_or_default();
    if value["tool_name"] != "Bash" || !measures_context(command) {
        return;
    }
    let cwd = value["cwd"]
        .as_str()
        .map(PathBuf::from)
        .or_else(|| crate::support::current_dir().ok());
    let Some(harness) = cwd.and_then(|dir| Harness::locate(&dir).ok()) else {
        return;
    };
    if let Err(error) = write_note(&harness, &transcript) {
        eprintln!("Aviso: a transcrição da sessão não foi anotada: {error:#}");
    }
}

fn write_note(harness: &Harness, transcript: &Path) -> Result<()> {
    let dir = state_dir(harness)?;
    fs::create_dir_all(&dir).with_context(|| format!("não criou {}", dir.display()))?;
    let file = dir.join(TRANSCRIPT_FILE);
    fs::write(&file, transcript.to_string_lossy().as_bytes())
        .with_context(|| format!("não gravou {}", file.display()))
}

/// Transcrição anotada pelo `pre-bash`; `None` sem anotação.
pub fn noted_transcript(harness: &Harness) -> Option<PathBuf> {
    let file = state_dir(harness).ok()?.join(TRANSCRIPT_FILE);
    let content = fs::read_to_string(file).ok()?;
    let path = content.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}
