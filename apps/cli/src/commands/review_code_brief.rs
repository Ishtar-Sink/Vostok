//! Roteiro e tabela de achados da revisão do código: critérios, casos, decisões e a coluna de
//! escopo (SPEC-130, RF-15 e CB-07).

use std::fs;

use anyhow::{bail, Result};

use super::quick::task_ref;
use super::review::{is_env_file, DiffFinding, FINDINGS_HEADER, NO_DECISION};
use super::task::layout;
use super::task_detail::{covered_rows, id_list, spec_text};
use super::task_documents::{decisions, DECISIONS};
use crate::changes::report;
use crate::harness::Harness;

pub(crate) const ROUTE_STEP: &str = "4. Confira se cada critério, requisito e caso de teste tem código e teste, e se as decisões foram seguidas. Em \"Muda o escopo\", responda sim quando a correção muda a spec ou um critério de aceite, e não nos demais casos.";
pub(crate) const CODE_HEADER: &str =
    "| # | Severidade | Onde | Problema | Sugestão | Muda o escopo |";
const SCOPE_CELL: usize = 5;
const YES: &str = "sim";
const NO: &str = "não";

/// Critérios, linhas da spec cobertas e decisões da tarefa; a parte sem conteúdo não sai.
pub(crate) fn sections(harness: &Harness, spec: &str, task: &str) -> Result<String> {
    let folder = task_ref::checked_folder(&harness.path("tasks")?, spec, task)?;
    let layout = layout();
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
    let covers = id_list(&folder, "covers");
    let rows = if covers.is_empty() {
        Vec::new()
    } else {
        covered_rows(&spec_text(harness, spec)?, &covers)
    };
    let parts = [
        ("Critérios", read(&layout.criteria)),
        ("Requisitos e casos de teste", rows.join("\n")),
        (
            DECISIONS,
            decisions(&read(&layout.execution)).unwrap_or_default(),
        ),
    ];
    Ok(parts
        .iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(title, text)| format!("# {title}\n\n{}\n\n", text.trim()))
        .collect())
}

/// Lista de todos os arquivos da diff que não cabe numa leitura (CB-07).
pub(crate) fn file_list(harness: &Harness, spec: &str, task: &str) -> Result<String> {
    let changes = report(harness, spec, task)?;
    let base = changes["base"].as_str().unwrap_or_default();
    let mut text = format!("A diff não cabe numa leitura. Leia todos os arquivos, um por um, com git diff {base} -- <arquivo>; o arquivo criado, leia inteiro.\n\n");
    for file in changes["files"].as_array().into_iter().flatten() {
        let path = file["path"].as_str().unwrap_or_default();
        if !is_env_file(path) {
            text.push_str(&format!(
                "- `{path}` ({}, +{} -{})\n",
                file["action"].as_str().unwrap_or_default(),
                file["added"].as_u64().unwrap_or(0),
                file["removed"].as_u64().unwrap_or(0)
            ));
        }
    }
    text.push('\n');
    Ok(text)
}

/// Recusa a tabela sem a coluna de escopo.
pub(crate) fn check_header(input: &str) -> Result<()> {
    if input.lines().any(|line| line.trim() == FINDINGS_HEADER) {
        bail!("a linha '{FINDINGS_HEADER}' não tem a coluna \"Muda o escopo\"; use: {CODE_HEADER}");
    }
    Ok(())
}

pub(crate) fn scope_of(cells: &[String], line: usize) -> Result<bool> {
    match cells.get(SCOPE_CELL).map_or("", String::as_str) {
        YES => Ok(true),
        NO => Ok(false),
        other => bail!("'{other}' na linha {line} não é sim nem não em \"Muda o escopo\""),
    }
}

/// Escopo gravado no arquivo da revisão; outra coisa é como se não estivesse lá.
pub(crate) fn stored_scope(cell: Option<&String>) -> Option<bool> {
    match cell.map(String::as_str) {
        Some(YES) => Some(true),
        Some(NO) => Some(false),
        _ => None,
    }
}

fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// Tabela gravada na revisão. A coluna de escopo vai no fim, depois da decisão, porque o painel lê
/// as colunas pela posição.
pub(crate) fn findings_table(findings: &[DiffFinding]) -> String {
    let with_scope = findings.iter().any(|item| item.changes_scope.is_some());
    let (title, rule) = if with_scope {
        (" Muda o escopo |", "---|")
    } else {
        ("", "")
    };
    let mut text = format!(
        "| # | Severidade | Onde | Problema | Sugestão | Decisão |{title}\n|---|---|---|---|---|---|{rule}\n"
    );
    for finding in findings {
        let cells = [
            &finding.severity,
            &finding.place,
            &finding.problem,
            &finding.suggestion,
        ]
        .map(|cell| escape_cell(cell))
        .join(" | ");
        let decision = escape_cell(finding.decision.as_deref().unwrap_or(NO_DECISION));
        text.push_str(&format!("| {} | {cells} | {decision} |", finding.number));
        if with_scope {
            text.push_str(match finding.changes_scope {
                Some(true) => " sim |",
                Some(false) => " não |",
                None => " - |",
            });
        }
        text.push('\n');
    }
    text
}
