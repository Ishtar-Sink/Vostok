//! Subitens da evidência: a leitura das listas (`Preparar:`, `Passos:`, `Antes:`, `Deve:` e `Bordas:`) e a validação única do plano e do ajuste da tarefa (SPEC-105, RF-32, RF-33, RF-42; SPEC-135, RF-01 a RF-03).

use std::path::Path;

use super::task::{DEFAULT_EVIDENCE_EXPECT, EVIDENCE_DEPENDS, EVIDENCE_REQUIRES, EVIDENCE_TIMEOUT};
use crate::support::{
    config_get, config_list, evidence_subitem_errors, is_indented, EvidenceFields,
};

pub const OBJECTIVE_FIELD: &str = "Objetivo";
pub const DONE_FIELD: &str = "Feito";
pub const MUST_FIELD: &str = "Deve";
pub const FAILS_IF_FIELD: &str = "Falha se";
pub const EDGES_FIELD: &str = "Bordas";
pub const PREPARE_FIELD: &str = "Preparar";
pub const STEPS_FIELD: &str = "Passos";
pub const BEFORE_FIELD: &str = "Antes";
pub const LIST_MAX_ITEMS: usize = 10;
pub const STEPS_MAX_ITEMS: usize = 20;
/// Subitens em lista numerada e o máximo de itens de cada um.
const LIST_FIELDS: [(&str, usize); 5] = [
    (PREPARE_FIELD, LIST_MAX_ITEMS),
    (STEPS_FIELD, STEPS_MAX_ITEMS),
    (BEFORE_FIELD, LIST_MAX_ITEMS),
    (MUST_FIELD, LIST_MAX_ITEMS),
    (EDGES_FIELD, LIST_MAX_ITEMS),
];
const TEXT_FIELDS: [&str; 4] = [OBJECTIVE_FIELD, DONE_FIELD, FAILS_IF_FIELD, EDGES_FIELD];

/// Subitem em lista de uma evidência: o texto na própria linha e os itens abaixo dela.
struct ListBlock<'t> {
    field: &'static str,
    max: usize,
    inline: &'t str,
    items: Vec<(&'t str, &'t str)>,
}

/// Subitens das evidências; sem `evidence_fields` na configuração, só o formato é conferido.
/// O subitem do texto esperado vale mesmo sem estar em `evidence_optional_fields`, que o
/// `vostok update` não completa em projetos antigos.
pub(crate) fn fields_of(tasks_yml: &Path) -> Option<EvidenceFields> {
    let required = config_list(tasks_yml, "evidence_fields").ok()?;
    let mut optional = config_list(tasks_yml, "evidence_optional_fields").unwrap_or_default();
    let expect = config_get(tasks_yml, "evidence_expect_field")
        .unwrap_or_else(|_| DEFAULT_EVIDENCE_EXPECT.to_string());
    for field in [
        expect.as_str(),
        EVIDENCE_REQUIRES,
        EVIDENCE_TIMEOUT,
        EVIDENCE_DEPENDS,
    ] {
        if !optional.iter().any(|known| known == field) {
            optional.push(field.to_string());
        }
    }
    Some(EvidenceFields { required, optional })
}

/// Campo e limite do título das evidências; sem as chaves (projeto antigo) não há limite.
pub(crate) fn title_of(tasks_yml: &Path) -> Option<(String, usize)> {
    let field = config_get(tasks_yml, "evidence_title_field").ok()?;
    let max = config_get(tasks_yml, "evidence_title_max").ok()?;
    Some((field, max.trim().parse().ok()?))
}

/// Texto depois de `  - {field}:` na própria linha, aparado; `None` se a linha não abre o subitem.
pub(crate) fn opening_text<'a>(line: &'a str, field: &str) -> Option<&'a str> {
    if !is_indented(line) {
        return None;
    }
    let rest = line
        .trim_start()
        .strip_prefix("- ")?
        .strip_prefix(field)?
        .strip_prefix(':')?;
    Some(rest.trim())
}

/// Item recuado `N. texto` como (número, texto aparado).
fn numbered_item(line: &str) -> Option<(&str, &str)> {
    if !is_indented(line) {
        return None;
    }
    let (number, rest) = line.trim().split_once('.')?;
    let numeric = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    let separated = rest.is_empty() || rest.starts_with(' ');
    (numeric && separated).then_some((number, rest.trim()))
}

/// Itens numerados do começo de `lines`, até a primeira linha que não é um item.
fn numbered_items<'t>(lines: &[&'t str]) -> Vec<(&'t str, &'t str)> {
    lines.iter().map_while(|line| numbered_item(line)).collect()
}

/// Textos dos itens do primeiro `{field}:` das linhas da evidência, na ordem; sem ele, lista vazia.
pub fn list_items(lines: &[&str], field: &str) -> Vec<String> {
    let Some(start) = lines
        .iter()
        .position(|line| opening_text(line, field).is_some())
    else {
        return Vec::new();
    };
    numbered_items(&lines[start + 1..])
        .into_iter()
        .map(|(_, text)| text.to_string())
        .collect()
}

/// Textos dos itens do primeiro `Deve:` das linhas da evidência, na ordem.
pub fn must_items(lines: &[&str]) -> Vec<String> {
    list_items(lines, MUST_FIELD)
}

/// Linhas do item da evidência `name` em "Evidências": a linha sem recuo e as recuadas abaixo dela,
/// sem as em branco, que a validação também ignora.
pub fn evidence_lines<'t>(verification: &'t str, name: &str) -> Vec<&'t str> {
    let start = format!("- `{name}`");
    let mut lines = verification
        .lines()
        .filter(|line| !line.trim().is_empty())
        .skip_while(|line| !line.starts_with(&start));
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    std::iter::once(first)
        .chain(lines.take_while(|line| is_indented(line)))
        .collect()
}

/// Subitem de texto novo sem texto (`  - Objetivo:`), com o nome do campo.
fn empty_field(line: &str) -> Option<&'static str> {
    if !is_indented(line) {
        return None;
    }
    let rest = line.trim_start().strip_prefix("- ")?.trim_end();
    TEXT_FIELDS
        .into_iter()
        .find(|field| rest == format!("{field}:"))
}

/// Lista aberta na primeira linha de `lines`. O `Bordas:` também aceita uma frase, e só é lista
/// sem texto na linha e com um item logo abaixo.
fn list_block<'t>(lines: &[&'t str]) -> Option<ListBlock<'t>> {
    let line = *lines.first()?;
    let (field, max, inline) = LIST_FIELDS
        .into_iter()
        .find_map(|(field, max)| Some((field, max, opening_text(line, field)?)))?;
    let items = numbered_items(&lines[1..]);
    if field == EDGES_FIELD && (!inline.is_empty() || items.is_empty()) {
        return None;
    }
    Some(ListBlock {
        field,
        max,
        inline,
        items,
    })
}

/// Problemas de uma lista: texto na própria linha, quantidade de itens e cada item.
fn block_errors(section: &str, evidence: &str, block: &ListBlock) -> Vec<String> {
    let ListBlock {
        field,
        max,
        inline,
        items,
    } = block;
    let mut errors = Vec::new();
    if !inline.is_empty() {
        errors.push(format!(
            "'{section}' com '{field}:' com texto na própria linha (use \"  - {field}:\" e os itens numerados abaixo dele): {evidence}"
        ));
    }
    if items.is_empty() {
        errors.push(format!(
            "'{section}' com '{field}:' sem itens (use de 1 a {max} itens \"    1. texto\" abaixo dele): {evidence}"
        ));
    }
    if items.len() > *max {
        errors.push(format!(
            "'{section}' com '{field}:' de mais de {max} itens ({}): {evidence}",
            items.len()
        ));
    }
    errors.extend(item_errors(section, evidence, block));
    errors
}

/// Itens fora da sequência ou sem texto.
fn item_errors(section: &str, evidence: &str, block: &ListBlock) -> Vec<String> {
    let field = block.field;
    let mut errors = Vec::new();
    for (position, (number, text)) in (1..).zip(&block.items) {
        if *number != position.to_string() {
            errors.push(format!(
                "'{section}' com item do '{field}:' fora da sequência (esperado {position}., veio {number}.): {evidence}"
            ));
        }
        if text.is_empty() {
            errors.push(format!(
                "'{section}' com item do '{field}:' vazio ({number}.): {evidence}"
            ));
        }
    }
    errors
}

/// Confere as listas e os campos de texto vazios; devolve os problemas e o texto com cada lista
/// dobrada numa linha.
fn fold_lists(text: &str, section: &str) -> (Vec<String>, String) {
    let lines: Vec<&str> = text.lines().collect();
    let mut errors = Vec::new();
    let mut folded: Vec<String> = Vec::new();
    let mut evidence = "";
    let mut opened: Vec<&str> = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if !line.trim().is_empty() && !is_indented(line) {
            evidence = line;
            opened.clear();
        }
        if let Some(block) = list_block(&lines[index..]) {
            index += 1 + block.items.len();
            errors.extend(block_errors(section, evidence, &block));
            if opened.contains(&block.field) {
                errors.push(format!(
                    "'{section}' com '{}:' repetido na mesma evidência: {evidence}",
                    block.field
                ));
            }
            opened.push(block.field);
            let texts: Vec<&str> = block.items.iter().map(|(_, text)| *text).collect();
            folded.push(format!("  - {}: {}", block.field, texts.join(" ")));
            continue;
        }
        index += 1;
        match empty_field(line) {
            Some(field) => errors.push(format!(
                "'{section}' com subitem '{field}' vazio (escreva o texto depois de \"{field}: \"): {evidence}"
            )),
            None => folded.push(line.to_string()),
        }
    }
    (errors, folded.join("\n"))
}

/// Problemas dos subitens de "Evidências": as listas e os campos de texto vazios são conferidos
/// aqui, e o resto, com cada lista dobrada numa linha, segue a validação de
/// `evidence_subitem_errors`.
pub fn subitem_errors(
    text: &str,
    section: &str,
    fields: Option<&EvidenceFields>,
    require: bool,
) -> Vec<String> {
    let (mut errors, folded) = fold_lists(text, section);
    errors.extend(evidence_subitem_errors(&folded, section, fields, require));
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn must_items_reads_the_items_in_order() {
        let lines = ["- `a`", "  - Deve:", "    1. primeiro", "    2. segundo"];
        assert_eq!(must_items(&lines), vec!["primeiro", "segundo"]);
    }

    #[test]
    fn must_items_is_empty_without_deve() {
        let lines = ["- `a`", "  - Falha: f", "    1. solto"];
        assert!(must_items(&lines).is_empty());
    }

    #[test]
    fn numbered_line_outside_deve_is_reported() {
        let errors = subitem_errors(
            "- `a`\n  - Bordas: b\n    1. solto",
            "Evidências",
            None,
            false,
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("fora do formato"), "{errors:?}");
    }

    #[test]
    fn deve_block_has_no_format_error() {
        let errors = subitem_errors("- `a`\n  - Deve:\n    1. x", "Evidências", None, false);
        assert!(errors.is_empty(), "{errors:?}");
    }
}
