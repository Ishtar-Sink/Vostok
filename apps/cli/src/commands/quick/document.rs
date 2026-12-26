//! README.md da avulsa: o texto de "Pedido" e "Pronto quando" vive nele e passa por cada regravação (SPEC-108, RF-03).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::commands::quick::task_ref;
use crate::commands::task::{layout, task_template_dir};
use crate::harness::Harness;
use crate::support::{render, template_leftovers};

pub(crate) const TEMPLATE: &str = "quick-readme.md";
pub(crate) const DONE_WHEN: &str = "## Pronto quando";
const REQUEST: &str = "## Pedido";
const FILES: &str = "## Arquivos";
const NO_REQUEST: &str = "#{TASK_REQUEST}";
const NO_DONE_WHEN: &str = "#{TASK_DONE_WHEN}";

/// Primeiro README da avulsa, só com as seções que o template preserva.
pub(crate) fn seed(request: &str) -> String {
    format!("\n{REQUEST}\n\n{request}\n\n{DONE_WHEN}\n\n{NO_DONE_WHEN}\n\n{FILES}\n")
}

pub(crate) fn template_path(harness: &Harness) -> Result<PathBuf> {
    Ok(harness
        .path("templates")?
        .join(task_template_dir(&harness.config_file("tasks.yml")))
        .join(TEMPLATE))
}

/// Textos de "Pedido" e "Pronto quando". O pedido pode ter títulos próprios, por isso o fim é o
/// último "Arquivos".
pub(crate) fn sections(text: &str) -> Option<(&str, &str)> {
    let [request, done_when, files] =
        [REQUEST, DONE_WHEN, FILES].map(|title| format!("\n{title}\n"));
    let rest = &text[text.find(&request)? + request.len()..];
    let (asked, rest) = rest.split_once(done_when.as_str())?;
    let done = &rest[..rest.rfind(&files)?];
    Some((asked.trim_matches('\n'), done.trim_matches('\n')))
}

fn without_comments(text: &str) -> String {
    let (mut visible, mut rest) = (String::new(), text);
    while let Some((before, comment)) = rest.split_once("<!--") {
        visible.push_str(before);
        rest = comment.split_once("-->").map_or("", |(_, after)| after);
    }
    visible + rest
}

fn is_blank(text: &str) -> bool {
    let visible = without_comments(text);
    visible.trim().is_empty() || !template_leftovers(&visible).is_empty()
}

fn readme_text(folder: &Path) -> String {
    fs::read_to_string(folder.join(&layout().readme)).unwrap_or_default()
}

/// Seções do README da avulsa que faltam ou seguem por preencher.
pub(crate) fn section_errors(folder: &Path) -> Vec<String> {
    let id = task_ref::spec_of(folder);
    let text = readme_text(folder);
    let missing = |title: &str| format!("{id}: seção ausente no README.md: '{title}'");
    if let Some(title) = [REQUEST, DONE_WHEN, FILES]
        .into_iter()
        .find(|title| !text.lines().any(|line| line == *title))
    {
        return vec![missing(title)];
    }
    // Com os três títulos, só a ordem trocada impede de separar as seções.
    let Some((request, done_when)) = sections(&text) else {
        return vec![missing(DONE_WHEN)];
    };
    [("Pedido", request), ("Pronto quando", done_when)]
        .into_iter()
        .filter(|(_, content)| is_blank(content))
        .map(|(name, _)| format!("{id}: a seção '{name}' está vazia"))
        .collect()
}

/// Acrescenta as seções da avulsa ao que o hash de execução cobre; a tarefa de spec não muda.
pub(crate) fn with_sections(folder: &Path, mut bytes: Vec<u8>) -> Vec<u8> {
    if !task_ref::is_quick_folder(folder) {
        return bytes;
    }
    let text = readme_text(folder);
    let covered = match sections(&text) {
        Some((request, done_when)) => format!("\n{REQUEST}\n{request}\n{DONE_WHEN}\n{done_when}\n"),
        None => "\n## sem seções\n".to_string(),
    };
    bytes.extend(covered.into_bytes());
    bytes
}

fn finished(template: &str, values: &HashMap<&str, String>) -> String {
    format!("{}\n", render(template, values).trim_end())
}

/// Texto do README da tarefa. Na avulsa sem o template ou com um título apagado, o arquivo volta
/// como está, para o que o usuário escreveu não se perder.
pub(crate) fn readme(
    folder: &Path,
    template: &str,
    mut values: HashMap<&str, String>,
) -> Result<String> {
    if !task_ref::is_quick_folder(folder) {
        return Ok(finished(template, &values));
    }
    let current = readme_text(folder);
    let Ok(quick) = fs::read_to_string(template_path(&Harness::locate(folder)?)?) else {
        return Ok(current);
    };
    let (request, done_when) = match sections(&current) {
        Some((request, done_when)) => (request, done_when),
        None if current.is_empty() => (NO_REQUEST, NO_DONE_WHEN),
        None => return Ok(current),
    };
    values.insert("QUICK_REQUEST", request.to_string());
    values.insert("QUICK_DONE_WHEN", done_when.to_string());
    Ok(finished(&quick, &values))
}
