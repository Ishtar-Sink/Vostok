//! Pausa e retomada do projeto (SPEC-127).

use anyhow::{bail, Result};

use super::project::{self, ProjectAutonomyState, ProjectState};
use crate::harness::Harness;
use crate::support::utc_datetime;

const APPROVED: &str = "approved";
const CLEAR: &str = "clear";

pub fn pause(harness: &Harness, project_id: &str, reason: Option<&str>) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    let id = state.id.clone();
    if !matches!(state.status.as_str(), APPROVED | CLEAR) {
        bail!(
            "o {id} está com status '{}'; só um projeto approved ou clear é pausado",
            state.status
        );
    }
    if let Some(paused_at) = &state.paused_at {
        bail!(
            "o {id} já está pausado desde {paused_at}: {}; retome com vostok project resume {id}",
            state.paused_reason.as_deref().unwrap_or("-")
        );
    }
    let reason = reason.map(one_line).unwrap_or_default();
    if reason.is_empty() {
        bail!("informe o motivo da pausa. Uso: vostok project pause {id} --motivo \"<palavras do usuário>\"");
    }
    let (autonomy, _) = project::project_autonomy_state(harness, project_id)?;
    if matches!(autonomy, ProjectAutonomyState::Active) {
        bail!("o {id} está sob o aval de condução; revogue antes com vostok project autonomy revoke {id} --motivo \"<palavras do usuário>\"");
    }
    let paused_at = utc_datetime();
    state.paused_at = Some(paused_at.clone());
    state.paused_reason = Some(reason.clone());
    state.save(harness)?;
    println!(
        "{id} pausado em {paused_at}: {reason}. O status continua {}.",
        state.status
    );
    Ok(())
}

pub fn resume(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if !state.is_paused() {
        bail!(
            "o {} não está pausado (status {}); nada a retomar",
            state.id,
            state.status
        );
    }
    state.paused_at = None;
    state.paused_reason = None;
    state.save(harness)?;
    println!("{} retomado; o status continua {}.", state.id, state.status);
    Ok(())
}

pub fn status_text(state: &ProjectState) -> String {
    match (&state.paused_at, shows_pause(state)) {
        (Some(paused_at), true) => format!(
            "{} (pausado em {paused_at}: {})",
            state.status,
            state.paused_reason.as_deref().unwrap_or("-")
        ),
        _ => state.status.clone(),
    }
}

pub fn list_text(state: &ProjectState) -> String {
    if shows_pause(state) {
        format!("{} (pausado)", state.status)
    } else {
        state.status.clone()
    }
}

fn shows_pause(state: &ProjectState) -> bool {
    state.is_paused() && matches!(state.status.as_str(), APPROVED | CLEAR)
}

/// Uma quebra de linha no motivo partiria o `estado.yml`.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
