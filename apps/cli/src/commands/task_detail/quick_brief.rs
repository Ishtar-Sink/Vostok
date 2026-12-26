//! Briefing do detalhamento da avulsa: Pedido, Pronto quando e os trechos citados neles (SPEC-129, RF-01).

use std::fs;
use std::path::Path;

use anyhow::{anyhow, Result};

use super::brief::{
    citations_of, header, setting, snippets_block, DEFAULT_BRIEF_WINDOW, KEY_BRIEF_WINDOW,
};
use super::is_placeholder_body;
use crate::commands::quick::document;
use crate::commands::task::{layout, Tasks};
use crate::harness::Harness;
use crate::output_budget::{print_parts, Parts};

pub(super) fn run(tasks: &Tasks, id: &str, task: &str, parte: Option<u32>) -> Result<()> {
    let file = tasks.find_task(id, task)?;
    let (request, done_when) = sections_of(&file, id)?;
    let title = format!("# Briefing do detalhamento da {id}");
    let blocks = vec![
        header(tasks, id, task, &file, &title)?,
        section_block("Pedido", id, &request),
        section_block("Pronto quando", id, &done_when),
        snippets(&tasks.harness, &request, &done_when),
    ];
    let command = format!("vostok task detail brief {id}");
    print_parts(
        &Parts {
            title: &title,
            blocks: &blocks,
            command: &command,
        },
        parte,
    )
}

fn sections_of(folder: &Path, id: &str) -> Result<(String, String)> {
    let text = fs::read_to_string(folder.join(&layout().readme)).unwrap_or_default();
    let (request, done_when) = document::sections(&text).ok_or_else(|| {
        anyhow!(
            "o README.md de {id} não tem as seções 'Pedido' e 'Pronto quando'; restaure os títulos"
        )
    })?;
    Ok((request.to_string(), done_when.to_string()))
}

fn section_block(title: &str, id: &str, text: &str) -> String {
    if text.trim().is_empty() || is_placeholder_body(text) {
        return format!(
            "## {title}\n\nNão preenchido: escreva o texto no README.md de {id} antes de detalhar.\n\n"
        );
    }
    format!("## {title}\n\n{text}\n\n")
}

fn snippets(harness: &Harness, request: &str, done_when: &str) -> String {
    let rows: Vec<String> = request
        .lines()
        .chain(done_when.lines())
        .map(str::to_string)
        .collect();
    let window = setting(harness, KEY_BRIEF_WINDOW, DEFAULT_BRIEF_WINDOW);
    snippets_block(harness, &citations_of(&rows, &[]), window)
}
