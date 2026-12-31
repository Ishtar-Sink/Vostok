//! O que é lido e conferido antes de qualquer decisão sobre a história, e os erros dela (SPEC-115, RF-19
//! a RF-21 e RN-14).

use std::fmt;

use crate::commands::project;
use crate::commands::quick::task_ref::is_spec_id;
use crate::commands::task::Tasks;
use crate::commands::task_cancel::refined_spec;
use crate::support::{config_get, frontmatter_get};

use super::proofs::Sheet;
use super::state::{Board, Standing};

pub(super) const NOTHING_SAVED: &str = "nada foi gravado";

/// Por que a decisão não foi gravada; o painel responde um código para cada um.
#[derive(Debug)]
pub(crate) enum DecideError {
    NotFound(String),
    Invalid(String),
    Conflict(String),
    Failed(anyhow::Error),
}

impl DecideError {
    pub(super) fn not_found(reason: impl fmt::Display) -> Self {
        Self::NotFound(refusal(reason))
    }

    pub(super) fn invalid(reason: impl fmt::Display) -> Self {
        Self::Invalid(refusal(reason))
    }

    pub(super) fn conflict(reason: impl fmt::Display) -> Self {
        Self::Conflict(refusal(reason))
    }
}

pub(super) fn refusal(reason: impl fmt::Display) -> String {
    format!("{reason}; {NOTHING_SAVED}")
}

impl fmt::Display for DecideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(text) | Self::Invalid(text) | Self::Conflict(text) => f.write_str(text),
            Self::Failed(error) => write!(f, "{error:#}"),
        }
    }
}

impl std::error::Error for DecideError {}

impl From<anyhow::Error> for DecideError {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error)
    }
}

/// O quadro da spec e as provas da história a decidir, lidos já sob a trava.
pub(super) struct Scene {
    pub(super) board: Board,
    position: usize,
    pub(super) sheet: Sheet,
    pub(super) spec_implemented: bool,
}

impl Scene {
    pub(super) fn load(tasks: &Tasks, spec_id: &str, sto_id: &str) -> Result<Self, DecideError> {
        if !is_spec_id(spec_id) || project::spec_files(&tasks.harness, spec_id)?.is_empty() {
            return Err(DecideError::not_found(format!(
                "spec {spec_id} não encontrada"
            )));
        }
        let board = Board::load(tasks, spec_id)?;
        if board.stories.is_empty() {
            return Err(DecideError::not_found(format!(
                "a spec {spec_id} não tem histórias; não há o que decidir"
            )));
        }
        let mut stories = board.stories.iter();
        let Some(position) = stories.position(|story| story.record.id == sto_id) else {
            return Err(DecideError::not_found(format!(
                "história {sto_id} não encontrada em {spec_id}; veja: vostok story list {spec_id}"
            )));
        };
        let spec_implemented = check_spec(tasks, spec_id)?;
        let sheet = Sheet::of(tasks, &board.stories[position])?;
        Ok(Self {
            board,
            position,
            sheet,
            spec_implemented,
        })
    }

    pub(super) fn standing(&self) -> &Standing {
        &self.board.stories[self.position]
    }

    /// As histórias abertas que não esperam mais nenhuma depois do aceite desta.
    pub(super) fn released(&self) -> Vec<String> {
        let id = &self.standing().record.id;
        let is_open = |story: &&Standing| story.members.iter().any(|member| !member.closed);
        let stories = self.board.stories.iter().filter(is_open);
        stories
            .filter(|story| story.waits_on == std::slice::from_ref(id))
            .map(|story| story.record.id.clone())
            .collect()
    }
}

/// Só a história de uma spec em andamento é decidida. Devolve se a spec já está pronta.
fn check_spec(tasks: &Tasks, spec_id: &str) -> Result<bool, DecideError> {
    let Some(spec) = refined_spec(&tasks.harness, spec_id)? else {
        return Err(DecideError::conflict(format!(
            "a {spec_id} está arquivada; a história só pode ser lida"
        )));
    };
    let config = tasks.harness.config_file("specs.yml");
    let planned = config_get(&config, "status.planned")?;
    let implemented = config_get(&config, "status.implemented")?;
    let status = frontmatter_get(&spec, "status")?;
    if status == planned || status == implemented {
        return Ok(status == implemented);
    }
    Err(DecideError::conflict(format!(
        "a {spec_id} está '{status}'; só história de spec '{planned}' ou '{implemented}' é decidida"
    )))
}
