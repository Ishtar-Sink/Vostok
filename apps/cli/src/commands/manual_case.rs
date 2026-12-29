//! Caso de teste manual: o roteiro lido da evidência e a recusa dele fora da evidência manual (SPEC-135).

use super::evidence_fields::{
    list_items, must_items, opening_text, BEFORE_FIELD, EDGES_FIELD, PREPARE_FIELD, STEPS_FIELD,
};
use super::evidence_marks::MarkItems;
use super::evidence_tests::blocks_of;
use super::task::evidence_item;
use crate::support::sha256_hex;

/// Subitens que só fazem sentido quando uma pessoa executa o teste.
const SCRIPT_FIELDS: [&str; 3] = [PREPARE_FIELD, STEPS_FIELD, BEFORE_FIELD];

/// Roteiro de uma evidência, cada lista na ordem em que foi escrita.
#[derive(Debug, Default, PartialEq)]
pub struct ManualCase {
    pub prepare: Vec<String>,
    pub steps: Vec<String>,
    pub before: Vec<String>,
    pub must: Vec<String>,
    pub edges: Edges,
}

/// Casos de borda: a frase única não recebe marca; os itens recebem.
#[derive(Debug, Default, PartialEq)]
pub enum Edges {
    #[default]
    Absent,
    Sentence(String),
    Items(Vec<String>),
}

/// Lê o roteiro das linhas da evidência.
pub fn read(lines: &[&str]) -> ManualCase {
    ManualCase {
        prepare: list_items(lines, PREPARE_FIELD),
        steps: list_items(lines, STEPS_FIELD),
        before: list_items(lines, BEFORE_FIELD),
        must: must_items(lines),
        edges: edges_of(lines),
    }
}

fn edges_of(lines: &[&str]) -> Edges {
    let sentence = lines
        .iter()
        .find_map(|line| opening_text(line, EDGES_FIELD))
        .unwrap_or_default();
    if !sentence.is_empty() {
        return Edges::Sentence(sentence.to_string());
    }
    let items = list_items(lines, EDGES_FIELD);
    if items.is_empty() {
        return Edges::Absent;
    }
    Edges::Items(items)
}

/// Diz se a evidência traz algo além do `Deve:` para a pessoa executar ou marcar.
pub fn has_script(lines: &[&str]) -> bool {
    let case = read(lines);
    let lists = [&case.prepare, &case.steps, &case.before];
    lists.iter().any(|list| !list.is_empty()) || matches!(case.edges, Edges::Items(_))
}

/// Impressão do texto inteiro do caso; o espaço no fim da linha não conta.
pub fn script_hash(lines: &[&str]) -> String {
    let text: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    sha256_hex(text.join("\n").as_bytes())
}

/// Itens que recebem marca; fora da evidência manual, só os do `Deve:`.
pub(crate) fn mark_items(lines: &[&str], manual: bool) -> MarkItems {
    let case = read(lines);
    let edges = match &case.edges {
        Edges::Items(items) => items.len(),
        Edges::Absent | Edges::Sentence(_) => 0,
    };
    MarkItems {
        before: if manual { case.before.len() } else { 0 },
        must: case.must.len(),
        edges: if manual { edges } else { 0 },
    }
}

/// Um problema por subitem do roteiro em evidência que não é do tipo `manual`.
pub(crate) fn kind_errors(text: &str, section: &str, manual: &str) -> Vec<String> {
    blocks_of(text)
        .iter()
        .filter(|block| !is_manual(block[0], manual))
        .flat_map(|block| {
            let head = block[0];
            script_fields(block).map(move |field| {
                format!("'{section}' com '{field}:' em evidência que não é ({manual}), use o subitem só em evidência ({manual}): {head}")
            })
        })
        .collect()
}

fn is_manual(head: &str, manual: &str) -> bool {
    evidence_item(head).is_some_and(|(_, kind, _)| kind == manual)
}

fn script_fields<'b>(block: &'b [&str]) -> impl Iterator<Item = &'static str> + 'b {
    SCRIPT_FIELDS
        .into_iter()
        .filter(|field| block.iter().any(|line| opening_text(line, field).is_some()))
}
