//! Mensagem de commit guardada na tarefa e reunida no commit de várias (SPEC-112, RF-06 e RF-07).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::commands::commit;
use crate::commands::task::{TaskDoc, Tasks};
use crate::harness::Harness;

pub const MESSAGE_FILE: &str = "commit.txt";

/// A primeira linha é o título do commit, então não pode faltar.
fn checked(message: &str) -> Option<&str> {
    let message = message.trim_end();
    message
        .lines()
        .next()
        .filter(|title| !title.trim().is_empty())
        .map(|_| message)
}

pub fn save(folder: &Path, message: &str) -> Result<PathBuf> {
    let Some(message) = checked(message) else {
        bail!("a mensagem de commit está vazia ou começa com linha em branco; comece pela linha do título; nada foi gravado");
    };
    let path = folder.join(MESSAGE_FILE);
    fs::write(&path, format!("{message}\n"))
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    Ok(path)
}

pub fn load(folder: &Path) -> Result<Option<String>> {
    let path = folder.join(MESSAGE_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    Ok(checked(&text).map(str::to_string))
}

/// Recebe as mensagens na ordem dos IDs das tarefas.
pub fn combined(messages: &[String]) -> Option<String> {
    let (first, others) = messages.split_first()?;
    if others.is_empty() {
        return Some(first.clone());
    }
    let title = first.lines().next().unwrap_or_default();
    let list: Vec<String> = others
        .iter()
        .filter_map(|message| message.lines().next())
        .map(|line| format!("- {line}"))
        .collect();
    let mut result = format!("{title}\n\n{}", list.join("\n"));
    let mut footer: Vec<&str> = Vec::new();
    for line in messages.iter().flat_map(|message| trailers(message)) {
        if !footer.contains(&line) {
            footer.push(line);
        }
    }
    if !footer.is_empty() {
        result = format!("{result}\n\n{}", footer.join("\n"));
    }
    Some(result)
}

/// O título nunca conta: sem linha em branco não há linhas finais.
fn trailers(message: &str) -> Vec<&str> {
    let lines: Vec<&str> = message.trim_end().lines().collect();
    let Some(blank) = lines.iter().rposition(|line| line.trim().is_empty()) else {
        return Vec::new();
    };
    let block = &lines[blank + 1..];
    if !block.iter().all(|line| is_trailer(line)) {
        return Vec::new();
    }
    block.to_vec()
}

fn is_trailer(line: &str) -> bool {
    line.split_once(": ").is_some_and(|(key, value)| {
        !key.is_empty()
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !value.trim().is_empty()
    })
}

pub fn record(spec: &str, task: &str) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let file = tasks.find_task(spec, task)?;
    if !TaskDoc::at(&file).folder() {
        bail!("a {task} está no arquivo único, que não guarda a mensagem de commit; converta com vostok task migrate {spec} e repita; nada foi gravado");
    }
    let message = commit::read_message()?;
    save(&file, &message)?;
    println!("Mensagem de commit da {task} gravada.");
    Ok(())
}
