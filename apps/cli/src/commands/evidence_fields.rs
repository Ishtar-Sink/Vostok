//! Subitens novos da evidência (`Objetivo:`, `Feito:`, `Deve:`, `Falha se:` e `Bordas:`): a leitura dos itens do `Deve:` e a validação única do plano e do ajuste da tarefa (SPEC-105, RF-32, RF-33, RF-42).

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
pub const MUST_MAX_ITEMS: usize = 10;
const TEXT_FIELDS: [&str; 4] = [OBJECTIVE_FIELD, DONE_FIELD, FAILS_IF_FIELD, EDGES_FIELD];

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

/// Texto depois de `  - Deve:` na própria linha, aparado; `None` se a linha não abre um `Deve:`.
fn must_text(line: &str) -> Option<&str> {
    if !is_indented(line) {
        return None;
    }
    let rest = line
        .trim_start()
        .strip_prefix("- ")?
        .strip_prefix(MUST_FIELD)?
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

/// Textos dos itens do primeiro `Deve:` das linhas da evidência, na ordem; sem `Deve:`, lista vazia.
pub fn must_items(lines: &[&str]) -> Vec<String> {
    let Some(start) = lines.iter().position(|line| must_text(line).is_some()) else {
        return Vec::new();
    };
    lines[start + 1..]
        .iter()
        .map_while(|line| numbered_item(line))
        .map(|(_, text)| text.to_string())
        .collect()
}

/// Linhas do item da evidência `name` em "Evidências": a linha sem recuo e as recuadas abaixo dela.
pub fn evidence_lines<'t>(verification: &'t str, name: &str) -> Vec<&'t str> {
    let start = format!("- `{name}`");
    let mut lines = verification
        .lines()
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

/// Problemas de um bloco `Deve:`: texto na própria linha, quantidade de itens e cada item.
fn block_errors(
    section: &str,
    evidence: &str,
    inline: &str,
    items: &[(&str, &str)],
) -> Vec<String> {
    let mut errors = Vec::new();
    if !inline.is_empty() {
        errors.push(format!(
            "'{section}' com 'Deve:' com texto na própria linha (use \"  - Deve:\" e os itens numerados abaixo dele): {evidence}"
        ));
    }
    if items.is_empty() {
        errors.push(format!(
            "'{section}' com 'Deve:' sem itens (use de 1 a {MUST_MAX_ITEMS} itens \"    1. texto\" abaixo dele): {evidence}"
        ));
    }
    if items.len() > MUST_MAX_ITEMS {
        errors.push(format!(
            "'{section}' com 'Deve:' de mais de {MUST_MAX_ITEMS} itens ({}): {evidence}",
            items.len()
        ));
    }
    for (position, (number, text)) in (1..).zip(items) {
        if *number != position.to_string() {
            errors.push(format!(
                "'{section}' com item do 'Deve:' fora da sequência (esperado {position}.): {number}. {text}"
            ));
        }
        if text.is_empty() {
            errors.push(format!("'{section}' com item do 'Deve:' vazio: {number}."));
        }
    }
    errors
}

/// Problemas dos subitens de "Evidências", com os subitens novos: o `Deve:` e os campos de texto
/// vazios são conferidos aqui, e o resto, com o `Deve:` dobrado numa linha, segue a validação de
/// `evidence_subitem_errors`.
pub fn subitem_errors(
    text: &str,
    section: &str,
    fields: Option<&EvidenceFields>,
    require: bool,
) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut errors = Vec::new();
    let mut folded: Vec<String> = Vec::new();
    let mut evidence = "";
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        index += 1;
        if !line.trim().is_empty() && !is_indented(line) {
            evidence = line;
        }
        if let Some(field) = empty_field(line) {
            errors.push(format!(
                "'{section}' com subitem '{field}' vazio (escreva o texto depois de \"{field}: \"): {evidence}"
            ));
            continue;
        }
        let Some(inline) = must_text(line) else {
            folded.push(line.to_string());
            continue;
        };
        let items: Vec<(&str, &str)> = lines[index..]
            .iter()
            .map_while(|line| numbered_item(line))
            .collect();
        index += items.len();
        errors.extend(block_errors(section, evidence, inline, &items));
        let texts: Vec<&str> = items.iter().map(|(_, text)| *text).collect();
        folded.push(format!("  - {MUST_FIELD}: {}", texts.join(" ")));
    }
    errors.extend(evidence_subitem_errors(
        &folded.join("\n"),
        section,
        fields,
        require,
    ));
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
