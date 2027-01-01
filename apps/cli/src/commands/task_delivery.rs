//! `entrega.md` da tarefa: seções, limite e mensagens (SPEC-130, RF-06 a RF-08).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::bug::without_comments;
use crate::harness::Harness;
use crate::support::{config_get, template_leftovers};

pub(crate) const DELIVERY_FILE: &str = "entrega.md";
const EXECUTED: &str = "O que foi executado";
const PROBLEMS: &str = "Problemas encontrados";
const EVIDENCE: &str = "Como interpretar as evidências";
const SECTIONS: [&str; 3] = [EXECUTED, PROBLEMS, EVIDENCE];
const LIMIT_KEY: &str = "delivery_max_chars";
const DEFAULT_MAX: usize = 2000;
const SECTION_MARK: &str = "## ";
const FENCE: &str = "```";
/// Nível dos títulos da entrega dentro de textos em que `##` e `###` já separam as partes.
const NESTED_MARK: &str = "#### ";

pub(crate) fn exists(task: &Path) -> bool {
    task.join(DELIVERY_FILE).is_file()
}

/// Título de seção da linha; nada dentro de um bloco de código.
fn section_title<'l>(line: &'l str, in_code: &mut bool) -> Option<&'l str> {
    if line.trim_start().starts_with(FENCE) {
        *in_code = !*in_code;
    }
    if *in_code {
        return None;
    }
    line.strip_prefix(SECTION_MARK).map(str::trim)
}

fn section_text(text: &str, section: &str) -> String {
    let (mut in_code, mut inside) = (false, false);
    let mut lines = Vec::new();
    for line in text.lines() {
        match section_title(line, &mut in_code) {
            Some(title) => inside = title == section,
            None if inside => lines.push(line),
            None => {}
        }
    }
    lines.join("\n").trim().to_string()
}

/// O que foi executado e os problemas encontrados, já escritos; vazios sem o arquivo ou no modelo.
#[cfg(feature = "painel")]
pub(crate) fn outcome(task: &Path) -> [String; 2] {
    let text = fs::read_to_string(task.join(DELIVERY_FILE)).unwrap_or_default();
    let text = without_comments(&text);
    [EXECUTED, PROBLEMS].map(|section| {
        let written = section_text(&text, section);
        if is_written(&written) {
            written
        } else {
            String::new()
        }
    })
}

fn is_written(text: &str) -> bool {
    !text.is_empty() && template_leftovers(text).is_empty()
}

/// Limite de caracteres do texto inteiro.
fn max_chars(harness: &Harness) -> Result<usize> {
    let value = config_get(&harness.config_file("tasks.yml"), LIMIT_KEY).unwrap_or_default();
    if value.is_empty() {
        return Ok(DEFAULT_MAX);
    }
    match value.parse() {
        Ok(max) if max > 0 => Ok(max),
        _ => bail!("valor inválido de {LIMIT_KEY} em tasks.yml: '{value}'; use um número inteiro maior que zero"),
    }
}

fn section_error(section: &str) -> String {
    let hint = if section == PROBLEMS {
        "; sem problemas, diga isso numa frase"
    } else {
        ""
    };
    format!("a seção '{section}' do {DELIVERY_FILE} está ausente ou vazia{hint}")
}

/// Problemas do texto cobrados no fim da tarefa (RF-08).
pub(crate) fn errors(harness: &Harness, task: &Path) -> Result<Vec<String>> {
    if !exists(task) {
        return Ok(vec![format!("o {DELIVERY_FILE} não existe; escreva-o com o que foi executado, os problemas encontrados e como interpretar as evidências")]);
    }
    let text = without_comments(&fs::read_to_string(task.join(DELIVERY_FILE))?);
    let mut errors: Vec<String> = SECTIONS
        .into_iter()
        .filter(|section| !is_written(&section_text(&text, section)))
        .map(section_error)
        .collect();
    let (size, max) = (text.trim().chars().count(), max_chars(harness)?);
    if size > max {
        errors.push(format!(
            "o {DELIVERY_FILE} tem {size} caracteres (máximo: {max})"
        ));
    }
    Ok(errors)
}

/// O texto escrito antes da execução é recusado (RF-06).
pub(crate) fn early_error(task: &Path) -> Option<String> {
    exists(task).then(|| {
        format!("o {DELIVERY_FILE} só é escrito depois da execução; tire-o do detalhamento")
    })
}

/// Instrução do `vostok task describe`.
pub(crate) fn guide(harness: &Harness) -> Result<String> {
    let max = max_chars(harness)?;
    let titles = SECTIONS.map(|section| format!("`{SECTION_MARK}{section}`"));
    Ok(format!("Escreva o `{DELIVERY_FILE}`, com até {max} caracteres, no formato do template `task/{DELIVERY_FILE}`: {}. Use linguagem que sirva de comentário no Jira, sem termos do harness, e cite as evidências pelo título. Sem problemas, diga isso numa frase. Parta do código pronto e das evidências, e não reescreva os outros documentos da tarefa.", titles.join(", ")))
}

/// Texto sem comentários, com os títulos um nível abaixo dos que separam as fontes; vazio sem o arquivo.
pub(crate) fn nested_text(task: &Path) -> String {
    let text = fs::read_to_string(task.join(DELIVERY_FILE)).unwrap_or_default();
    let text = without_comments(&text);
    let mut in_code = false;
    let lines: Vec<String> = text
        .trim()
        .lines()
        .map(|line| match section_title(line, &mut in_code) {
            Some(title) => format!("{NESTED_MARK}{title}"),
            None => line.to_string(),
        })
        .collect();
    lines.join("\n")
}
