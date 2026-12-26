//! Perguntas do projeto: a recusa com pergunta `aberta` e a contagem das abertas na rodada
//! (SPEC-113, RF-14, RF-15).

use std::fs;

use anyhow::{bail, Context, Result};

use crate::commands::project::{self, problem_lines};
use crate::commands::question::state;
use crate::commands::question::store::{self, QuestionFile};
use crate::harness::Harness;
use crate::support::{markdown_cell, markdown_section, markdown_table_rows};

const QUESTIONS_SECTION: &str = "Perguntas do projeto";
const OPEN_STATUS: &str = "aberta";
const COUNTED_STEP: &str = "refine";

/// Linhas `<número>: <pergunta>` das perguntas `aberta` da decomposição.
fn open_in_decomposition(content: &str) -> Vec<String> {
    let section = markdown_section(content, QUESTIONS_SECTION).unwrap_or_default();
    markdown_table_rows(&section)
        .iter()
        .filter(|row| markdown_cell(row, 4) == OPEN_STATUS)
        .map(|row| format!("{}: {}", markdown_cell(row, 1), markdown_cell(row, 2)))
        .collect()
}

pub(crate) fn require_answered(harness: &Harness, project_id: &str) -> Result<()> {
    let path = project::project_dir(harness, project_id).join(project::DECOMPOSITION_FILE);
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let open = open_in_decomposition(&content);
    if open.is_empty() {
        return Ok(());
    }
    bail!(
        "a decomposição de {project_id} tem perguntas do projeto abertas; o projeto continua em draft:\n{}\nLeve cada uma ao usuário e tire o status `aberta`; a que não tiver resposta vira pendência do projeto em projeto.md.",
        problem_lines(&open)
    )
}

/// O número informado vale; sem ele, o refine conta as perguntas do arquivo do projeto, se existir.
pub(crate) fn round_open(
    harness: &Harness,
    project_id: &str,
    step: &str,
    informed: Option<u32>,
) -> Result<Option<u32>> {
    if informed.is_some() || step != COUNTED_STEP {
        return Ok(informed);
    }
    if !store::file_path(harness, project_id)?.is_file() {
        return Ok(None);
    }
    let file = QuestionFile::load(harness, project_id)?;
    let open = state::open_count(&state::statuses(&file.questions));
    Ok(Some(u32::try_from(open)?))
}
