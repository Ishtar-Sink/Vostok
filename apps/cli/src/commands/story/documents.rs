//! As histórias nas fontes e no documento da finalização (SPEC-115, RF-28).

use anyhow::Result;

use crate::commands::task::Tasks;
use crate::harness::Harness;

use super::brief::with_tests;
use super::state::{Board, Standing, State};

const NO_ACCEPT: &str = "sem aceite";
const TABLE_HEADER: &str = "| História | Título | Tarefas | Aceite |\n|---|---|---|---|";

fn standings(harness: &Harness, spec_id: &str) -> Result<Vec<Standing>> {
    let board = Board::read(&Tasks::new(harness.clone())?, spec_id)?;
    Ok(board.map(|board| board.stories).unwrap_or_default())
}

/// Bloco das fontes com o mapa de histórias; vazio sem histórias.
pub(crate) fn sources_lines(harness: &Harness, spec_id: &str) -> Result<Vec<String>> {
    let stories = standings(harness, spec_id)?;
    if stories.is_empty() {
        return Ok(Vec::new());
    }
    let mut lines = vec!["## Histórias".to_string()];
    for story in &stories {
        let record = &story.record;
        lines.push(String::new());
        lines.push(format!("### {}: {}", record.id, record.title));
        lines.push(String::new());
        lines.push(format!("- Valor: {}", record.value));
        lines.push(format!("- Estado: {}", story.state.label()));
        lines.push(format!("- Aceite: {}", accept_text(story)));
        lines.push(format!("- Tarefas: {}", record.tasks.join(", ")));
        let criteria = (1..).zip(&record.criteria).map(with_tests);
        lines.extend(criteria.map(|line| format!("- {line}")));
    }
    Ok(lines)
}

/// Data e origem do aceite que vale; o anulado e o de história cancelada não contam.
fn accept_text(story: &Standing) -> String {
    let last = story.record.decisions.last();
    match last.filter(|_| story.state == State::Accepted) {
        Some(accept) => format!("{} ({})", accept.at, accept.origin),
        None => NO_ACCEPT.to_string(),
    }
}

/// Tabela das histórias para o documento montado pela CLI; `None` sem histórias.
pub(crate) fn document_section(harness: &Harness, spec_id: &str) -> Result<Option<String>> {
    let rows: Vec<String> = standings(harness, spec_id)?.iter().map(table_row).collect();
    if rows.is_empty() {
        return Ok(None);
    }
    let rows = rows.join("\n");
    Ok(Some(format!("### Histórias\n\n{TABLE_HEADER}\n{rows}")))
}

fn table_row(story: &Standing) -> String {
    let record = &story.record;
    format!(
        "| {} | {} | {} | {} |",
        record.id,
        record.title.replace('|', "\\|"),
        record.tasks.join(", "),
        accept_text(story)
    )
}

/// Grava cada bloco não vazio seguido de uma linha em branco.
pub(crate) fn push_blocks(out: &mut String, blocks: &[Vec<String>]) {
    for block in blocks.iter().filter(|block| !block.is_empty()) {
        out.push_str(&block.join("\n"));
        out.push_str("\n\n");
    }
}
