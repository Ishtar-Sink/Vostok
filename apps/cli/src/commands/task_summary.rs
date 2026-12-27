//! `resumo.md` da tarefa: partes, limites, linguagem e descrição do card (SPEC-130, RF-05 a RF-09).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::bug::without_comments;
use super::task_flow::is_lean;
use crate::harness::Harness;
use crate::support::{config_get, template_leftovers};

pub(crate) const SUMMARY_FILE: &str = "resumo.md";
pub(crate) const PLAN_PART: &str = "Vai mudar";
pub(crate) const DONE_PART: &str = "Ficou pronto";
const DEFAULT_PLAN_MAX: usize = 300;
const DEFAULT_DONE_MAX: usize = 600;
const LIMITS_KEY: &str = "summary_max_chars";
const CLI_NAME: &str = "vostok";
/// Palavras que só quem conhece o harness entende.
const HARNESS_TERMS: [&str; 4] = ["onda", "ondas", "baseline", "coordenador"];
const ID_PREFIXES: [&str; 12] = [
    "RF", "RNF", "RN", "CA", "CB", "CT", "EV", "DEC", "TASK", "SPEC", "QT", "PROJ",
];
const MAX_EXTENSION: usize = 5;
const CODE: &str = "código";
const PATH: &str = "caminho";
const COMMAND: &str = "comando";
const TERM: &str = "termo do harness";

/// Texto do `resumo.md`, vazio sem o arquivo.
fn summary_text(task: &Path) -> String {
    fs::read_to_string(task.join(SUMMARY_FILE)).unwrap_or_default()
}

fn label(part: &str) -> String {
    format!("**{part}:**")
}

/// Texto de uma parte, da linha com o rótulo até a outra parte ou o fim.
fn part_text(text: &str, part: &str) -> Option<String> {
    let (own, others) = (label(part), [PLAN_PART, DONE_PART].map(label));
    let mut lines: Option<Vec<String>> = None;
    for line in without_comments(text).lines() {
        if let Some(rest) = line.strip_prefix(&own) {
            lines.get_or_insert_with(Vec::new).push(rest.to_string());
        } else if others.iter().any(|other| line.starts_with(other)) {
            if lines.is_some() {
                break;
            }
        } else if let Some(found) = &mut lines {
            found.push(line.to_string());
        }
    }
    lines.map(|lines| lines.join("\n").trim().to_string())
}

/// Limite de caracteres de uma parte, lido de `summary_max_chars: { plan: N, done: N }`.
fn max_chars(harness: &Harness, key: &str, default: usize) -> Result<usize> {
    let limits = config_get(&harness.config_file("tasks.yml"), LIMITS_KEY).unwrap_or_default();
    let value = limits
        .trim_matches(['{', '}', ' '])
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .find(|(name, _)| name.trim() == key)
        .map(|(_, value)| value.trim());
    let Some(value) = value else {
        return Ok(default);
    };
    match value.parse() {
        Ok(max) if max > 0 => Ok(max),
        _ => bail!("valor inválido de {LIMITS_KEY}.{key} em tasks.yml: '{value}'; use um número inteiro maior que zero"),
    }
}

/// Limite de "Ficou pronto", citado na instrução do `vostok task describe`.
pub(crate) fn done_max(harness: &Harness) -> Result<usize> {
    max_chars(harness, "done", DEFAULT_DONE_MAX)
}

/// Palavra sem a pontuação das pontas; o começo de caminho e de opção fica.
fn bare(word: &str) -> &str {
    word.trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | '/' | '~' | '-'))
        .trim_end_matches(|c: char| !c.is_alphanumeric() && c != '/')
}

fn has_extension(word: &str) -> bool {
    word.rsplit_once('.').is_some_and(|(name, extension)| {
        name.contains(char::is_alphanumeric)
            && (1..=MAX_EXTENSION).contains(&extension.len())
            && extension.bytes().all(|byte| byte.is_ascii_lowercase())
    })
}

fn is_date(word: &str) -> bool {
    word.split('/')
        .all(|piece| !piece.is_empty() && piece.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_path(word: &str) -> bool {
    let rooted = ["/", "./", "~/"]
        .iter()
        .any(|start| word.len() > start.len() && word.starts_with(start));
    rooted || has_extension(word) || (word.matches('/').count() > 1 && !is_date(word))
}

fn is_option(word: &str) -> bool {
    word.strip_prefix("--")
        .is_some_and(|name| name.starts_with(char::is_alphanumeric))
}

fn is_harness_term(word: &str) -> bool {
    HARNESS_TERMS.contains(&word.to_lowercase().as_str())
        || word.split_once('-').is_some_and(|(prefix, number)| {
            ID_PREFIXES.contains(&prefix)
                && !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// Trechos recusados de um texto sem código entre crases, na ordem: o tipo e o trecho.
fn refused_words(text: &str) -> Vec<(&'static str, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut found = Vec::new();
    for (index, raw) in words.iter().enumerate() {
        let word = bare(raw);
        let next = words.get(index + 1).map_or("", |next| bare(next));
        if is_path(word) {
            found.push((PATH, word.to_string()));
        } else if is_option(word) {
            found.push((COMMAND, word.to_string()));
        } else if raw.ends_with(CLI_NAME) && word == CLI_NAME && !next.is_empty() {
            found.push((COMMAND, format!("{word} {next}")));
        } else {
            found.extend(
                word.split(|c: char| !c.is_alphanumeric() && c != '-')
                    .filter(|piece| is_harness_term(piece))
                    .map(|piece| (TERM, piece.to_string())),
            );
        }
    }
    found
}

/// Trechos que quem não é técnico não entende, na ordem do texto (CB-16).
fn refused_language(text: &str) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('`') {
        found.extend(refused_words(before));
        let Some((code, tail)) = after.split_once('`') else {
            rest = after;
            break;
        };
        found.push((CODE, format!("`{code}`")));
        rest = tail;
    }
    found.extend(refused_words(rest));
    found
}

/// Problemas de uma parte já escrita: variável por preencher, tamanho e linguagem.
fn content_errors(file: &str, part: &str, text: &str, max: Result<usize>) -> Vec<String> {
    if !template_leftovers(text).is_empty() {
        return template_leftovers(file)
            .into_iter()
            .map(|(line, text)| format!("variável sem preencher: {line}:{text}"))
            .collect();
    }
    let mut errors = Vec::new();
    let size = text.chars().count();
    match max {
        Ok(max) if size > max => errors.push(format!(
            "a parte '{part}' do {SUMMARY_FILE} tem {size} caracteres (máximo: {max})"
        )),
        Ok(_) => {}
        Err(error) => errors.push(error.to_string()),
    }
    errors.extend(refused_language(text).into_iter().map(|(kind, piece)| {
        format!("a parte '{part}' do {SUMMARY_FILE} tem {kind}: '{piece}'; escreva em linguagem simples")
    }));
    errors
}

fn missing(part: &str, what: &str) -> String {
    format!("a parte '{part}' não está em {SUMMARY_FILE}; escreva o que a tarefa {what}, em linguagem simples")
}

/// Regras de "Vai mudar". Fora da execução, "Ficou pronto" ainda não pode existir (RF-06).
pub(crate) fn plan_errors(harness: &Harness, task: &Path, running: bool) -> Result<Vec<String>> {
    if !is_lean(task)? {
        return Ok(Vec::new());
    }
    let file = summary_text(task);
    let mut errors = match part_text(&file, PLAN_PART).filter(|text| !text.is_empty()) {
        Some(text) => {
            let max = max_chars(harness, "plan", DEFAULT_PLAN_MAX);
            content_errors(&file, PLAN_PART, &text, max)
        }
        None => vec![missing(PLAN_PART, "vai mudar")],
    };
    if !running && part_text(&file, DONE_PART).is_some() {
        errors.push(format!(
            "a parte '{DONE_PART}' do {SUMMARY_FILE} só é escrita na execução; tire-a do detalhamento"
        ));
    }
    Ok(errors)
}

/// Regras de "Ficou pronto", cobradas no fim da tarefa (RF-08).
pub(crate) fn done_errors(harness: &Harness, task: &Path) -> Result<Vec<String>> {
    if !is_lean(task)? {
        return Ok(Vec::new());
    }
    let file = summary_text(task);
    let text = done_text(&file);
    if text.is_empty() {
        return Ok(vec![missing(DONE_PART, "entregou")]);
    }
    Ok(content_errors(&file, DONE_PART, &text, done_max(harness)))
}

/// Descrição do card: o que ficou pronto ou, antes disso, o que vai mudar, numa linha só (RF-09).
pub(crate) fn card_text(task: &Path) -> Option<String> {
    if !is_lean(task).unwrap_or(false) {
        return None;
    }
    let file = summary_text(task);
    [DONE_PART, PLAN_PART]
        .into_iter()
        .filter_map(|part| part_text(&file, part))
        .find(|text| !text.is_empty() && template_leftovers(text).is_empty())
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Texto de "Ficou pronto", vazio sem ele.
pub(crate) fn done_text(text: &str) -> String {
    part_text(text, DONE_PART).unwrap_or_default()
}
