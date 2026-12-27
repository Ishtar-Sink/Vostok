//! Formato da tarefa (`flow`) e regra de risco, lidos do `estado.yml` (SPEC-130).

use std::path::Path;

use anyhow::{bail, Result};

use super::plan::{blank_trim, table_rows, FACTS_HEADING};
use super::task::layout;
use crate::models::PROFILES;
use crate::support::{config_get, config_list, frontmatter_lines, markdown_cell};

/// Formato das tarefas criadas antes da chave `flow`.
const LEGACY_FORMAT: u32 = 1;
/// Primeiro formato com as decisões no roteiro e o texto de entrega no fim.
const LEAN_FORMAT: u32 = 2;
const YES: &str = "sim";
const NO: &str = "não";
/// Células de uma linha da tabela de fatos com as seis colunas, contando as bordas.
const FACT_CELLS: usize = 8;
const RISK_CELL: usize = 6;

pub fn format_of(state: &Path) -> Result<u32> {
    parse_format(&state_value(state, "flow")?, &state.display().to_string())
}

fn parse_format(value: &str, place: &str) -> Result<u32> {
    if value.is_empty() || value == "null" {
        return Ok(LEGACY_FORMAT);
    }
    match value.parse() {
        Ok(format) => Ok(format),
        Err(_) => bail!("valor inválido de flow em {place}: '{value}'; use 1 ou 2"),
    }
}

/// Formato lido do cabeçalho do texto montado da tarefa.
pub fn content_is_lean(content: &str) -> Result<bool> {
    let lines = frontmatter_lines(content).unwrap_or_default();
    let value = lines.iter().find_map(|line| line.strip_prefix("flow:"));
    Ok(parse_format(value.unwrap_or_default().trim(), "cabeçalho da tarefa")? >= LEAN_FORMAT)
}

/// Estado de uma tarefa do fluxo novo. Sem o arquivo, a tarefa é antiga.
pub(crate) fn state_is_lean(state: &Path) -> Result<bool> {
    Ok(state.is_file() && format_of(state)? >= LEAN_FORMAT)
}

/// Tarefa do fluxo novo; o arquivo único nunca é.
pub fn is_lean(task: &Path) -> Result<bool> {
    state_is_lean(&task.join(&layout().state))
}

/// Tarefa de risco: a do perfil de julgamento ou a que o plano marcou com risco alto (RN-01).
pub fn is_high_risk(state: &Path, tasks_yml: &Path) -> Result<bool> {
    if state_value(state, "high_risk")? == YES {
        return Ok(true);
    }
    let judgment = config_list(tasks_yml, "profile_levels")
        .ok()
        .and_then(|levels| levels.into_iter().next_back())
        .unwrap_or_else(|| PROFILES[PROFILES.len() - 1].to_string());
    Ok(state_value(state, "profile")? == judgment)
}

/// A tarefa nova sem risco não passa por ensaio nem por revisão do roteiro (RF-12, RF-13).
pub(crate) fn skips_preparation(task: &Path, tasks_yml: &Path) -> Result<bool> {
    Ok(is_lean(task)? && !is_high_risk(&task.join(&layout().state), tasks_yml)?)
}

pub(crate) fn dispensed_line(step: &str, ids: &[String]) -> String {
    format!("Dispensadas {step} (sem risco): {}.", ids.join(", "))
}

/// Valor de `high_risk` da tarefa, tirado da tabela de fatos do plano, que some na aprovação.
pub(crate) fn risk_value(plan: &str, id: &str) -> String {
    let risky = table_rows(plan, FACTS_HEADING).iter().any(|row| {
        let cells: Vec<&str> = row.split('|').collect();
        cells.len() == FACT_CELLS
            && markdown_cell(row, 1) == id
            && blank_trim(cells[RISK_CELL]).to_lowercase() == YES
    });
    if risky { YES } else { NO }.to_string()
}

/// Valor da chave no estado, vazio sem ela; o arquivo ausente é erro.
fn state_value(state: &Path, key: &str) -> Result<String> {
    if !state.is_file() {
        bail!("estado da tarefa não encontrado: {}", state.display());
    }
    Ok(config_get(state, key).unwrap_or_default())
}

/// Fatos de esforço de uma tarefa, como gravados no plano.
pub(crate) struct Facts {
    pub(crate) create: i64,
    pub(crate) change: i64,
    pub(crate) contract: bool,
    pub(crate) inference: bool,
    pub(crate) risk: bool,
}

impl Facts {
    pub(crate) fn has(&self, name: &str) -> bool {
        match name {
            "public_contract" => self.contract,
            "inference" => self.inference,
            "high_risk" => self.risk,
            _ => false,
        }
    }
}
