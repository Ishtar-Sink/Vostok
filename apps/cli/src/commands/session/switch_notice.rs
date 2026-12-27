//! Frase pronta para a próxima sessão e aviso do teto de contexto (RF-19).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{context_size, state_dir};
use crate::commands::autonomy::context_block::active_ids;
use crate::commands::metrics::load_config;
use crate::harness::Harness;
use crate::support::sha256_hex;

const CEILING_DIR: &str = "ceiling";
const MARKER_NAME_LEN: usize = 16;
const THOUSAND: u64 = 1000;

/// Frase que a pessoa cola na sessão nova, citando o item com aval quando há.
pub fn resume_phrase(id: Option<&str>) -> String {
    match id {
        Some(id) => format!("Continue a condução da {id} de onde parou."),
        None => "Continue o trabalho de onde parou.".to_string(),
    }
}

/// Aviso do teto, uma vez por ultrapassagem; `None` sem medida, abaixo do teto ou já avisado.
pub fn ceiling_notice(harness: &Harness, transcript: &Path) -> Option<String> {
    let tokens = context_size::of_transcript(transcript)?;
    let ceiling = load_config(harness).alarms.coordinator_context;
    let marker = marker_path(harness, transcript);
    if tokens <= ceiling {
        if let Ok(marker) = marker {
            rearm(&marker);
        }
        return None;
    }
    if marker.as_ref().is_ok_and(|marker| marker.exists()) {
        return None;
    }
    if let Err(error) = marker.and_then(|marker| write_marker(&marker, tokens)) {
        eprintln!("Aviso: o aviso do teto não foi anotado e pode se repetir: {error:#}");
    }
    let ids = active_ids(harness);
    Some(format!(
        "Contexto em {} mil tokens, acima do teto de {} mil. Para uma sessão mais barata, abra outra e cole: \"{}\"",
        tokens / THOUSAND,
        ceiling / THOUSAND,
        resume_phrase(ids.first().map(String::as_str))
    ))
}

fn marker_path(harness: &Harness, transcript: &Path) -> Result<PathBuf> {
    let hash = sha256_hex(transcript.to_string_lossy().as_bytes());
    Ok(state_dir(harness)?
        .join(CEILING_DIR)
        .join(&hash[..MARKER_NAME_LEN]))
}

fn rearm(marker: &Path) {
    if !marker.is_file() {
        return;
    }
    if let Err(error) = fs::remove_file(marker) {
        eprintln!("Aviso: o aviso do teto não foi rearmado: {error}");
    }
}

fn write_marker(marker: &Path, tokens: u64) -> Result<()> {
    if let Some(dir) = marker.parent() {
        fs::create_dir_all(dir).with_context(|| format!("não criou {}", dir.display()))?;
    }
    fs::write(marker, tokens.to_string())
        .with_context(|| format!("não gravou {}", marker.display()))
}
