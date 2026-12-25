//! Comandos `rules add` e `rules edit`, fora de `rules.rs`, que já passa do limite de linhas.

use std::path::PathBuf;

use anyhow::{bail, Result};
use clap::Subcommand;

use super::cycle::outcome::{Outcome, StopKind};
use super::rules::{highest_number, is_removed_rule, read, write, RULES_DIR};
use crate::harness::Harness;
use crate::support::{is_kebab_case, join_records, records};

const ADD_USAGE: &str = "vostok rules add <categoria> \"<texto>\"";
const EDIT_USAGE: &str = "vostok rules edit <categoria> <NN> \"<texto>\"";
const NEXT_STEP: &str = "vostok rules validate";

#[derive(Debug, Subcommand)]
pub enum TextCommand {
    /// Acrescenta uma regra no fim da categoria, com o próximo ID livre.
    Add { category: String, text: String },
    /// Troca o texto de uma regra ativa, mantendo o ID.
    Edit {
        category: String,
        number: String,
        text: String,
    },
}

pub fn run(harness: &Harness, command: TextCommand) -> Result<()> {
    match command {
        TextCommand::Add { category, text } => add(harness, &category, &text),
        TextCommand::Edit {
            category,
            number,
            text,
        } => edit(harness, &category, &number, &text),
    }
}

pub(super) fn parse_number(number: &str) -> Result<u32> {
    let valid = (1..=2).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    if !valid {
        bail!("número de regra inválido '{number}': use 1 ou 2 dígitos (ex.: 03)");
    }
    Ok(number.parse()?)
}

fn add(harness: &Harness, category: &str, text: &str) -> Result<()> {
    let text = valid_input(category, text).inspect_err(|_| print_next(ADD_USAGE))?;
    let path = category_path(harness, category);
    if !path.exists() {
        return missing_category(category);
    }
    let content = read(&path)?;
    let number = highest_number(&content, category) + 1;
    write(&path, &appended(&content, category, number, text))?;
    println!("Regra project/{category}-{number:02} gravada em {RULES_DIR}/{category}.md");
    Outcome::new(NEXT_STEP).finish(false)
}

fn edit(harness: &Harness, category: &str, number: &str, text: &str) -> Result<()> {
    let (text, number) = valid_input(category, text)
        .and_then(|text| Ok((text, parse_number(number)?)))
        .inspect_err(|_| print_next(EDIT_USAGE))?;
    let path = category_path(harness, category);
    if !path.exists() {
        return missing_category(category);
    }
    let content = read(&path)?;
    write(&path, &replaced(&content, category, number, text)?)?;
    println!("Regra project/{category}-{number:02} alterada em {RULES_DIR}/{category}.md");
    Outcome::new(NEXT_STEP).finish(false)
}

/// Devolve o texto aparado, depois de conferir a categoria e o texto.
fn valid_input<'a>(category: &str, text: &'a str) -> Result<&'a str> {
    if !is_kebab_case(category) {
        bail!("categoria inválida '{category}': use kebab-case (ex.: code-style)");
    }
    let text = text.trim();
    if text.is_empty() {
        bail!("o texto da regra está vazio");
    }
    if text.contains(['\n', '\r']) {
        bail!("o texto da regra deve ter uma linha só");
    }
    Ok(text)
}

fn category_path(harness: &Harness, category: &str) -> PathBuf {
    harness.root.join(RULES_DIR).join(format!("{category}.md"))
}

fn missing_category(category: &str) -> Result<()> {
    let next = format!("vostok rules create-category {category} \"<título>\" \"<propósito>\"");
    Outcome::new(next)
        .stopped(
            StopKind::Agent,
            format!("a categoria '{category}' não existe"),
        )
        .finish(false)
}

fn print_next(next: &str) {
    println!("Próximo: {next}");
}

/// A primeira regra da categoria fica separada do propósito por uma linha vazia.
fn appended(content: &str, category: &str, number: u32, text: &str) -> String {
    let body = content.trim_end();
    let follows_rule = body
        .lines()
        .last()
        .is_some_and(|line| line.starts_with("[project/"));
    let separator = if follows_rule { "\n" } else { "\n\n" };
    format!("{body}{separator}[project/{category}-{number:02}]: {text}\n")
}

/// O conteúdo com o texto da regra trocado; recusa a regra inexistente ou removida.
fn replaced(content: &str, category: &str, number: u32, text: &str) -> Result<String> {
    let rule = format!("project/{category}-{number:02}");
    let prefix = format!("[{rule}]: ");
    let mut lines: Vec<String> = records(content).into_iter().map(String::from).collect();
    if !lines.iter().any(|line| line.starts_with(&prefix)) {
        print_next(&format!("conferir o número em {RULES_DIR}/{category}.md"));
        bail!("a regra [{rule}] não existe em {RULES_DIR}/{category}.md");
    }
    if lines.iter().any(|line| is_removed_rule(line, &prefix)) {
        print_next(&format!("vostok rules add {category} \"<texto>\""));
        bail!("a regra [{rule}] foi removida; o ID não volta");
    }
    for line in lines.iter_mut().filter(|line| line.starts_with(&prefix)) {
        *line = format!("{prefix}{text}");
    }
    Ok(join_records(&lines))
}
