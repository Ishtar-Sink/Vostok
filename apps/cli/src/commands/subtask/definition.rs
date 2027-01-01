//! Leitura e validação da subseção "Subtarefas" do `execucao.md` e o resumo da prova (SPEC-116, RF-01, RF-02).

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::json;

use super::card;
use super::checks::{self, Problem};
use crate::commands::quick::task_ref;
use crate::commands::task::{is_task_folder, layout};
use crate::support::{markdown_subsection, sha256_hex};

/// Subseção do `execucao.md` com a lista.
pub const SUBTASKS: &str = "Subtarefas";
pub(super) const STEPS: &str = "Passos";
const FENCE: &str = "```";
const DEFINITION_LENGTH: usize = 8;

/// Uma subtarefa da lista; `line` é a linha do item no `execucao.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtask {
    pub id: String,
    pub title: String,
    pub description: String,
    pub proof: Proof,
    pub steps: Vec<u32>,
    /// O texto de cada passo de `steps`, com o número da lista.
    pub step_texts: Vec<String>,
    pub line: usize,
}

/// Como a subtarefa é provada: um teste, que falha antes do código, ou uma prova de outro tipo.
#[derive(Debug, Clone, PartialEq)]
pub enum Proof {
    Test {
        command: String,
        files: Vec<String>,
        expected: Option<String>,
    },
    Check {
        command: String,
        reason: String,
    },
}

impl Proof {
    pub fn command(&self) -> &str {
        match self {
            Proof::Test { command, .. } | Proof::Check { command, .. } => command,
        }
    }

    /// Resumo do que define a prova. ID, título e passos ficam fora, para o estado sobreviver a eles.
    pub fn definition(&self) -> String {
        let fields = match self {
            Proof::Test {
                command,
                files,
                expected,
            } => {
                let files: BTreeSet<&String> = files.iter().collect();
                json!(["test", command, files, expected, null])
            }
            Proof::Check { command, reason } => json!(["check", command, [], null, reason]),
        };
        let mut digest = sha256_hex(fields.to_string().as_bytes());
        digest.truncate(DEFINITION_LENGTH);
        digest
    }
}

/// A lista antiga, sem descrição, continua legível; a validação cobra o campo.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Descriptions {
    Required,
    Optional,
}

/// Uma ocorrência de uma subseção: a linha do título e as linhas dela fora de bloco de código.
pub(super) struct Section<'a> {
    pub(super) heading: usize,
    pub(super) lines: Vec<(usize, &'a str)>,
}

fn sections<'a>(text: &'a str, title: &str) -> Vec<Section<'a>> {
    let mut found: Vec<Section> = Vec::new();
    let (mut in_code, mut inside) = (false, false);
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if line.trim_start().starts_with(FENCE) {
            in_code = !in_code;
        } else if in_code {
            continue;
        } else if line.starts_with("### ") || line.starts_with("## ") {
            inside = line.strip_prefix("### ").map(str::trim) == Some(title);
            if inside {
                found.push(Section {
                    heading: number,
                    lines: Vec::new(),
                });
            }
        } else if let Some(section) = found.last_mut().filter(|_| inside) {
            section.lines.push((number, line));
        }
    }
    found
}

/// Números da lista "Passos".
fn listed_steps(steps: &Section) -> BTreeSet<u32> {
    let number = |line: &str| line.split_once(". ")?.0.parse().ok();
    steps
        .lines
        .iter()
        .filter_map(|(_, line)| number(line))
        .collect()
}

/// Texto do arquivo; o que não existe conta como vazio, porque a falta dele já é acusada por outra validação.
fn text_of(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        text => text.with_context(|| format!("não foi possível ler {}", path.display())),
    }
}

/// Subseção e problemas do `execucao.md`; a lista só vale quando não há problema.
fn inspect_execution(text: &str, descriptions: Descriptions) -> (Vec<Subtask>, Vec<Problem>) {
    let found = sections(text, SUBTASKS);
    let Some(section) = found.first() else {
        return (Vec::new(), Vec::new());
    };
    let mut problems = Vec::new();
    if let Some(second) = found.get(1) {
        let text = "a subseção 'Subtarefas' está repetida; deixe uma só, depois de 'Passos'";
        problems.push(Problem::of_list(second.heading, text));
    }
    let steps = sections(text, STEPS).into_iter().next();
    if steps
        .as_ref()
        .is_some_and(|steps| section.heading < steps.heading)
    {
        let text = "a subseção 'Subtarefas' vem antes de 'Passos'; mova-a para depois";
        problems.push(Problem::of_list(section.heading, text));
    }
    let (items, loose) = checks::read_items(section);
    problems.extend(loose);
    let listed = steps.as_ref().map(listed_steps);
    problems.extend(checks::check(&items, section.heading, listed.as_ref()));
    if descriptions == Descriptions::Required {
        problems.extend(checks::missing_descriptions(&items));
    }
    problems.sort_by_key(|problem| problem.line);
    (with_step_texts(&items, text), problems)
}

fn with_step_texts(items: &[checks::Item], execution: &str) -> Vec<Subtask> {
    let blocks = card::step_blocks(execution);
    let filled = |mut subtask: Subtask| {
        let texts = subtask.steps.iter().filter_map(|step| blocks.get(step));
        subtask.step_texts = texts.cloned().collect();
        subtask
    };
    items
        .iter()
        .filter_map(checks::Item::subtask)
        .map(filled)
        .collect()
}

/// Subtarefas e problemas da tarefa em pasta, com os números de linha dos arquivos no disco.
fn inspect(task: &Path, descriptions: Descriptions) -> Result<(Vec<Subtask>, Vec<String>)> {
    let layout = layout();
    let execution = text_of(&task.join(&layout.execution))?;
    let (list, problems) = inspect_execution(&execution, descriptions);
    let mut messages: Vec<String> = problems
        .iter()
        .map(|problem| problem.message(&layout.execution))
        .collect();
    for name in [&layout.verification, &layout.criteria] {
        for section in sections(&text_of(&task.join(name))?, SUBTASKS) {
            let text = format!("a subseção 'Subtarefas' está fora do lugar; deixe uma só, no {}, depois de 'Passos'", layout.execution);
            messages.push(Problem::of_list(section.heading, text).message(name));
        }
    }
    Ok((list, messages))
}

/// Subtarefas da tarefa; vazio sem a subseção ou na tarefa em arquivo único.
pub fn read(task: &Path) -> Result<Vec<Subtask>> {
    if !is_task_folder(task) {
        return Ok(Vec::new());
    }
    let (list, problems) = inspect(task, Descriptions::Optional)?;
    if !problems.is_empty() {
        bail!("{}", problems.join("\n"));
    }
    Ok(list)
}

/// Problemas da subseção para a validação da tarefa; vazio sem ela.
pub(crate) fn errors(task: &Path, content: &str) -> Result<Vec<String>> {
    if is_task_folder(task) {
        return Ok(inspect(task, Descriptions::Required)?.1);
    }
    let section = markdown_subsection(content, &layout().execution_section, SUBTASKS);
    Ok(Vec::from_iter(section.map(|_| {
        format!(
            "a subseção 'Subtarefas' só vale na tarefa em pasta; converta com: vostok task migrate {}",
            task_ref::spec_of(task)
        )
    })))
}
