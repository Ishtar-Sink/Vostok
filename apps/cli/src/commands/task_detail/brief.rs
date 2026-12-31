//! Briefing recortado do detalhamento de uma tarefa (SPEC-123, RF-09 a RF-13, RF-17).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::{
    dependencies_with_status, id_list, joined, lean, personas_and_model, task_path, CONTEXT_COMMAND,
};
use crate::commands::story::brief as story_brief;
use crate::commands::task::{layout, Tasks};
use crate::harness::Harness;
use crate::output_budget::{print_parts, Parts};
use crate::support::{config_get, markdown_section, markdown_subsection};

const DEFAULT_TASKS_PER_SUBAGENT: usize = 2;
pub(super) const DEFAULT_BRIEF_WINDOW: usize = 40;
const KEY_TASKS_PER_SUBAGENT: &str = "detail_tasks_per_subagent";
pub(super) const KEY_BRIEF_WINDOW: &str = "detail_brief_window";
const CONTRACTS_SECTION: &str = "Contratos e interfaces";
const COMPONENTS_SECTION: &str = "Componentes afetados";
const SENTENCE_MARKER: &str = "**Em uma frase**";
const CHANGES_MARKER: &str = "**O que muda**";
const CREATE_ACTION: &str = "criar";

/// Caminho citado pela spec; `create` quando a linha de componentes o marca como `criar`.
struct Citation {
    path: String,
    create: bool,
}

/// Caminhos e identificadores entre crases das linhas cobertas e dos componentes ligados.
pub(super) struct Citations {
    paths: Vec<Citation>,
    identifiers: Vec<String>,
}

pub(super) fn run(tasks: &Tasks, spec: &str, task: &str, parte: Option<u32>) -> Result<()> {
    let file = tasks.find_task(spec, task)?;
    let spec_text = spec_text(&tasks.harness, spec)?;
    let covers = id_list(&file, "covers");
    let rows = covered_rows(&spec_text, &covers);
    let components = linked_components(&spec_text, &covers);
    let citations = citations_of(&rows, &components);
    let title = format!("# Briefing do detalhamento da {task} da {spec}");
    let mut blocks = vec![header(tasks, spec, task, &file, &title)?];
    if let Some(story) = story_brief::block(&tasks.harness, spec, task)? {
        blocks.push(format!("## História\n\n{story}\n\n"));
    }
    blocks.push(ids_block(&rows));
    blocks.push(contracts_block(&spec_text));
    blocks.extend(dependency_blocks(tasks, spec, &file)?);
    blocks.push(snippets_block(
        &tasks.harness,
        &citations,
        setting(&tasks.harness, KEY_BRIEF_WINDOW, DEFAULT_BRIEF_WINDOW),
    ));
    let command = format!("vostok task detail brief {spec} {task}");
    print_parts(
        &Parts {
            title: &title,
            blocks: &blocks,
            command: &command,
        },
        parte,
    )
}

pub(crate) fn spec_text(harness: &Harness, spec: &str) -> Result<String> {
    let files = crate::commands::project::spec_files(harness, spec)?;
    match files.first() {
        Some(file) => Ok(fs::read_to_string(file)?),
        None => bail!("spec refinada {spec} não encontrada"),
    }
}

pub(super) fn setting(harness: &Harness, key: &str, default: usize) -> usize {
    config_get(&harness.config_file("tasks.yml"), key)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

pub(super) fn header(
    tasks: &Tasks,
    spec: &str,
    task: &str,
    file: &Path,
    title: &str,
) -> Result<String> {
    let profile = crate::models::task_profile(&tasks.harness, file);
    let (personas, model) = personas_and_model(tasks, &profile)?;
    let dependencies = dependencies_with_status(&tasks.tasks_root.join(spec), file);
    let context = match joined(&dependencies) {
        text if text.is_empty() => "-".to_string(),
        text => text,
    };
    let per_subagent = setting(
        &tasks.harness,
        KEY_TASKS_PER_SUBAGENT,
        DEFAULT_TASKS_PER_SUBAGENT,
    );
    let limits = lean::limits_block(file)?;
    let split = lean::split_block(file);
    Ok(format!(
        "{title}\nTarefa: {task} ({profile})\nPersonas: {personas}\nModelo do detalhamento: {model}\nContexto: {context}\nTarefas por subagente de passada única: {per_subagent}\nComando de contexto: {CONTEXT_COMMAND}\n\n{limits}{split}"
    ))
}

/// Primeira linha da spec que começa com `| {id} |`, para cada ID coberto, na ordem.
pub(crate) fn covered_rows(spec_text: &str, covers: &[String]) -> Vec<String> {
    covers
        .iter()
        .filter_map(|id| {
            let prefix = format!("| {id} |");
            spec_text
                .lines()
                .find(|line| line.starts_with(&prefix))
                .map(str::to_string)
        })
        .collect()
}

fn ids_block(rows: &[String]) -> String {
    if rows.is_empty() {
        return "## IDs cobertos\n\nNenhum ID coberto.\n\n".to_string();
    }
    format!("## IDs cobertos\n\n{}\n\n", rows.join("\n"))
}

fn contracts_block(spec_text: &str) -> String {
    let body = match markdown_section(spec_text, CONTRACTS_SECTION) {
        Some(text) => text.trim().to_string(),
        None => "A spec não tem a seção.".to_string(),
    };
    format!("## {CONTRACTS_SECTION}\n\n{body}\n\n")
}

fn dependency_blocks(tasks: &Tasks, spec: &str, file: &Path) -> Result<Vec<String>> {
    let dir = tasks.tasks_root.join(spec);
    let done: Vec<String> = dependencies_with_status(&dir, file)
        .into_iter()
        .filter(|(_, status)| *status == tasks.status.done)
        .map(|(id, _)| id)
        .collect();
    if done.is_empty() {
        return Ok(vec![
            "## Dependências\n\nNenhuma dependência concluída.\n\n".to_string(),
        ]);
    }
    let mut blocks = vec!["## Dependências\n\n".to_string()];
    for id in done {
        let path = task_path(&dir, &id);
        let text = lean::dependency_context(&tasks.harness, &path)?
            .unwrap_or_else(|| dependency_summary(&technical_text(&path)));
        blocks.push(format!("### {id}\n{text}\n\n"));
    }
    Ok(blocks)
}

fn technical_text(path: &Path) -> String {
    let names = layout();
    if path.is_dir() {
        return fs::read_to_string(path.join(&names.technical)).unwrap_or_default();
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    markdown_subsection(&text, &names.description_section, &names.technical_heading)
        .unwrap_or_default()
}

fn lines_after<'a>(text: &'a str, marker: &str) -> Option<impl Iterator<Item = &'a str>> {
    let mut lines = text.lines();
    lines.by_ref().find(|line| line.trim() == marker)?;
    Some(lines.skip_while(|line| line.trim().is_empty()))
}

fn dependency_summary(text: &str) -> String {
    let sentence = lines_after(text, SENTENCE_MARKER)
        .map(|lines| {
            lines
                .take_while(|line| !line.trim().is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|sentence| !sentence.is_empty());
    let table = lines_after(text, CHANGES_MARKER)
        .map(|lines| {
            lines
                .take_while(|line| line.trim_start().starts_with('|'))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .filter(|table| !table.is_empty());
    if sentence.is_none() && table.is_none() {
        return text.trim().to_string();
    }
    let sentence = sentence.map(|text| format!("Em uma frase: {text}"));
    [sentence, table]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// IDs `PREFIXO-NN` do texto, com `RF-06 a RF-08` expandido em RF-06, RF-07 e RF-08.
fn ids_in(text: &str) -> Vec<String> {
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|word| !word.is_empty())
        .collect();
    let mut ids = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let Some((prefix, number)) = split_id(word) else {
            continue;
        };
        let end = match (
            words.get(index + 1),
            words.get(index + 2).and_then(|w| split_id(w)),
        ) {
            (Some(&"a"), Some((last_prefix, last))) if last_prefix == prefix => last,
            _ => number.clone(),
        };
        let width = number.len();
        let (from, to) = (
            number.parse::<u32>().unwrap_or(0),
            end.parse::<u32>().unwrap_or(0),
        );
        for value in from..=to.max(from) {
            ids.push(format!("{prefix}-{value:0width$}"));
        }
    }
    ids
}

fn split_id(word: &str) -> Option<(&str, String)> {
    let (prefix, number) = word.split_once('-')?;
    let valid = !prefix.is_empty()
        && prefix.chars().all(|c| c.is_ascii_uppercase())
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit());
    valid.then(|| (prefix, number.to_string()))
}

/// Linhas de "Componentes afetados" cujo texto cita algum ID coberto, com a marca `criar`.
fn linked_components(spec_text: &str, covers: &[String]) -> Vec<(String, bool)> {
    let Some(section) = markdown_section(spec_text, COMPONENTS_SECTION) else {
        return Vec::new();
    };
    section
        .lines()
        .filter(|line| line.starts_with('|'))
        .filter(|line| ids_in(line).iter().any(|id| covers.contains(id)))
        .map(|line| {
            let action = line.split('|').nth(2).map(str::trim);
            (line.to_string(), action == Some(CREATE_ACTION))
        })
        .collect()
}

fn code_spans(line: &str) -> impl Iterator<Item = &str> {
    line.split('`').skip(1).step_by(2)
}

fn is_path(span: &str) -> bool {
    if span.contains(char::is_whitespace) {
        return false;
    }
    let last = span.rsplit('/').next().unwrap_or(span);
    match last.rsplit_once('.') {
        Some((name, extension)) => {
            !name.is_empty()
                && (1..=5).contains(&extension.len())
                && extension.chars().all(|c| c.is_ascii_alphabetic())
        }
        None => false,
    }
}

fn is_identifier(span: &str) -> bool {
    !span.is_empty()
        && !span.starts_with(|c: char| c.is_ascii_digit())
        && span.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && span.chars().any(|c| c == '_' || c.is_ascii_uppercase())
}

pub(super) fn citations_of(rows: &[String], components: &[(String, bool)]) -> Citations {
    let mut citations = Citations {
        paths: Vec::new(),
        identifiers: Vec::new(),
    };
    let lines = rows
        .iter()
        .map(|line| (line, false))
        .chain(components.iter().map(|(line, create)| (line, *create)));
    for (line, create) in lines {
        for span in code_spans(line) {
            if is_path(span) && !citations.paths.iter().any(|known| known.path == span) {
                citations.paths.push(Citation {
                    path: span.to_string(),
                    create,
                });
            } else if is_identifier(span)
                && !citations.identifiers.iter().any(|known| known == span)
            {
                citations.identifiers.push(span.to_string());
            }
        }
    }
    citations
}

pub(super) fn snippets_block(harness: &Harness, citations: &Citations, window: usize) -> String {
    if citations.paths.is_empty() {
        return "## Trechos\n\nNenhum caminho citado nas linhas cobertas.\n".to_string();
    }
    let root = harness.root.parent().unwrap_or(&harness.root);
    let lines: Vec<String> = citations
        .paths
        .iter()
        .flat_map(|citation| path_lines(root, citation, &citations.identifiers, window))
        .collect();
    format!("## Trechos\n\n{}\n", lines.join("\n"))
}

fn path_lines(
    root: &Path,
    citation: &Citation,
    identifiers: &[String],
    window: usize,
) -> Vec<String> {
    let path = &citation.path;
    let Ok(bytes) = fs::read(root.join(path)) else {
        let note = if citation.create {
            "a criar"
        } else {
            "não encontrado"
        };
        return vec![format!("- {path} ({note})")];
    };
    if identifiers.is_empty() {
        return vec![format!("- {path} (leia o arquivo inteiro)")];
    }
    let text = String::from_utf8_lossy(&bytes);
    let ranges = merged_ranges(&text, identifiers, window);
    if ranges.is_empty() {
        let list = identifiers.join(", ");
        return vec![format!(
            "- {path} (identificadores não encontrados: {list}; leia o arquivo inteiro)"
        )];
    }
    ranges
        .into_iter()
        .map(|(start, end, names)| format!("- {path}:{start}-{end} ({})", names.join(", ")))
        .collect()
}

/// Intervalos `(início, fim, nomes)` em torno de cada ocorrência, com os que se tocam fundidos.
fn merged_ranges(
    text: &str,
    identifiers: &[String],
    window: usize,
) -> Vec<(usize, usize, Vec<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    let half = window / 2;
    let mut ranges: Vec<(usize, usize, Vec<String>)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        for name in identifiers.iter().filter(|name| has_word(line, name)) {
            let start = number.saturating_sub(half).max(1);
            let end = (number + half).min(lines.len());
            match ranges.last_mut() {
                Some(last) if start <= last.1 => {
                    last.1 = last.1.max(end);
                    if !last.2.contains(name) {
                        last.2.push(name.clone());
                    }
                }
                _ => ranges.push((start, end, vec![name.clone()])),
            }
        }
    }
    ranges
}

fn has_word(line: &str, word: &str) -> bool {
    let is_word_char = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(word).any(|(start, found)| {
        let before = line[..start].chars().next_back();
        let after = line[start + found.len()..].chars().next();
        !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
    })
}
