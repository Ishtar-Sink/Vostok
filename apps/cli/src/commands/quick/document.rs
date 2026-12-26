//! README.md da avulsa: o texto de "Pedido" e "Pronto quando" vive nele e passa por cada regravação (SPEC-108, RF-03).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::commands::quick::task_ref;
use crate::commands::task::{layout, task_template_dir};
use crate::harness::Harness;
use crate::support::render;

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
fn sections(text: &str) -> Option<(&str, &str)> {
    let [request, done_when, files] =
        [REQUEST, DONE_WHEN, FILES].map(|title| format!("\n{title}\n"));
    let rest = &text[text.find(&request)? + request.len()..];
    let (asked, rest) = rest.split_once(done_when.as_str())?;
    let done = &rest[..rest.rfind(&files)?];
    Some((asked.trim_matches('\n'), done.trim_matches('\n')))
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
    let current = fs::read_to_string(folder.join(&layout().readme)).unwrap_or_default();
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
