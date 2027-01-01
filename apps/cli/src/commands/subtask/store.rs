//! Estado de cada subtarefa no bloco `subtasks` do `estado.yml`, achado pela prova (SPEC-116, RF-08).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{Map, Value};

use super::definition::{self, Subtask};
use crate::commands::question::yaml;
use crate::commands::quick::task_ref;
use crate::commands::state_block::{indented_end, is_key_line, with_task_block};
use crate::commands::task::{is_task_folder, layout, utc_now};

const KEY: &str = "subtasks";
const NULL: &str = "null";
const OUTPUT_DIR: &str = "validation/subtasks";
const FIELDS: [&str; 10] = [
    "id",
    "status",
    "definition",
    "before_exit",
    "before_at",
    "after_exit",
    "after_at",
    "test_hash",
    "test_changed",
    "delivery",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    Red,
    Done,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Red => "red",
            Status::Done => "done",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Status::Pending, Status::Red, Status::Done]
            .into_iter()
            .find(|status| status.as_str() == text)
    }
}

/// O que está gravado de uma subtarefa: `before` é a execução antes do código e `after`, a de depois.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub status: Status,
    pub definition: String,
    pub before_exit: Option<i32>,
    pub before_at: Option<String>,
    pub after_exit: Option<i32>,
    pub after_at: Option<String>,
    pub test_hash: Option<String>,
    pub test_changed: bool,
    pub delivery: Option<String>,
}

/// Falha confirmada, ou o resultado de antes da prova sem teste; o que havia de depois sai.
pub(super) fn failed_before(record: &Record, code: i32, hash: Option<String>) -> Record {
    Record {
        status: Status::Red,
        definition: record.definition.clone(),
        before_exit: Some(code),
        before_at: Some(utc_now()),
        test_hash: hash,
        ..Record::default()
    }
}

pub(super) fn passed_after(
    record: &Record,
    code: i32,
    hash: Option<String>,
    delivery: Option<String>,
) -> Record {
    Record {
        status: Status::Done,
        after_exit: Some(code),
        after_at: Some(utc_now()),
        test_changed: record.test_hash != hash,
        delivery,
        ..record.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub subtask: Subtask,
    pub record: Record,
}

/// Problema do bloco, com a linha do arquivo.
struct Unreadable {
    line: usize,
    problem: String,
}

impl Unreadable {
    fn at(line: usize, problem: impl Into<String>) -> Self {
        Self {
            line,
            problem: problem.into(),
        }
    }
}

/// Subtarefas na ordem da lista, cada uma com o estado gravado da prova dela.
pub fn load(task: &Path) -> Result<Vec<Progress>> {
    let subtasks = definition::read(task)?;
    if subtasks.is_empty() {
        return Ok(Vec::new());
    }
    let mut records = read_block(&state_path(task))?.1;
    let progress = subtasks.into_iter().map(|subtask| {
        let definition = subtask.proof.definition();
        let found = records.iter().position(|one| one.definition == definition);
        let record = found.map(|index| records.swap_remove(index));
        Progress {
            subtask,
            record: record.unwrap_or_else(|| Record {
                definition,
                ..Record::default()
            }),
        }
    });
    Ok(progress.collect())
}

/// Grava o que saiu de `pending`, na ordem e com o ID de agora; o que saiu da lista sai do bloco.
pub fn save(task: &Path, items: &[Progress]) -> Result<()> {
    if !is_task_folder(task) {
        bail!(
            "a tarefa está em arquivo único; converta com: vostok task migrate {}; nada foi gravado",
            task_ref::spec_of(task)
        );
    }
    let path = state_path(task);
    let (content, _) = read_block(&path)?;
    let started: Vec<&Progress> = items
        .iter()
        .filter(|item| item.record.status != Status::Pending)
        .collect();
    let has_block = content.lines().any(|line| is_key_line(line, KEY));
    if started.is_empty() && !has_block {
        return Ok(());
    }
    let updated = with_task_block(&content, KEY, &block_lines(&started));
    crate::safe_write::write(&path, updated)
        .with_context(|| format!("não foi possível gravar {}", path.display()))
}

pub fn done_count(items: &[Progress]) -> usize {
    let done = |item: &&Progress| item.record.status == Status::Done;
    items.iter().filter(done).count()
}

/// A próxima subtarefa: a primeira ainda não feita.
pub fn next(items: &[Progress]) -> Option<&Progress> {
    items.iter().find(|item| item.record.status != Status::Done)
}

/// Pasta das saídas da prova; não é criada aqui.
pub fn output_dir(task: &Path, definition: &str) -> PathBuf {
    task.join(&layout().evidence_dir)
        .join(OUTPUT_DIR)
        .join(definition)
}

fn state_path(task: &Path) -> PathBuf {
    task.join(&layout().state)
}

fn block_lines(items: &[&Progress]) -> Vec<String> {
    if items.is_empty() {
        return vec![format!("{KEY}: []")];
    }
    let mut lines = vec![format!("{KEY}:")];
    for item in items {
        let mut prefix = "  - ";
        for (name, value) in FIELDS.iter().zip(values_of(item)) {
            lines.push(format!("{prefix}{name}: {value}"));
            prefix = "    ";
        }
    }
    lines
}

/// Valores na ordem de `FIELDS`. A definição é sempre a da prova de agora.
fn values_of(item: &Progress) -> [String; 10] {
    let record = &item.record;
    let code = |value: Option<i32>| value.map_or(NULL.to_string(), |code| code.to_string());
    let text = |value: &Option<String>| value.clone().unwrap_or_else(|| NULL.to_string());
    [
        item.subtask.id.clone(),
        record.status.as_str().to_string(),
        item.subtask.proof.definition(),
        code(record.before_exit),
        text(&record.before_at),
        code(record.after_exit),
        text(&record.after_at),
        text(&record.test_hash),
        record.test_changed.to_string(),
        record.delivery.as_ref().map_or(NULL.to_string(), |phrase| {
            Value::String(phrase.clone()).to_string()
        }),
    ]
}

/// Texto do estado e os registros do bloco; sem o bloco, nenhum.
fn read_block(path: &Path) -> Result<(String, Vec<Record>)> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let lines: Vec<String> = content.lines().map(String::from).collect();
    let refused = |problem: String| {
        anyhow!(
            "{}: {problem}; corrija a linha; nada foi gravado",
            path.display()
        )
    };
    let Some(start) = lines.iter().position(|line| is_key_line(line, KEY)) else {
        return Ok((content, Vec::new()));
    };
    let end = indented_end(&lines, start);
    let at_line = |found: Unreadable| refused(format!("linha {}: {}", found.line, found.problem));
    check_after(&lines, end).map_err(at_line)?;
    let value =
        yaml::parse(&masked(&lines, start, end)).map_err(|error| refused(error.to_string()))?;
    let records = records_of(&value[KEY], &item_lines(&lines, start, end), start + 1);
    Ok((content, records.map_err(at_line)?))
}

/// Recusa o que o leitor não veria: a chave de novo e a linha recuada separada do bloco.
fn check_after(lines: &[String], end: usize) -> Result<(), Unreadable> {
    let rest = || lines.iter().enumerate().skip(end);
    let skipped = |line: &str| line.trim().is_empty() || line.starts_with('#');
    if let Some((index, _)) = rest()
        .find(|(_, line)| !skipped(line))
        .filter(|(_, line)| line.starts_with(' '))
    {
        return Err(Unreadable::at(
            index + 1,
            format!("linha solta depois do bloco '{KEY}'"),
        ));
    }
    match rest().find(|(_, line)| is_key_line(line, KEY)) {
        Some((index, _)) => Err(Unreadable::at(index + 1, format!("chave repetida {KEY}"))),
        None => Ok(()),
    }
}

/// O estado só com as linhas do bloco: as outras ficam em branco para o número da linha não mudar.
fn masked(lines: &[String], start: usize, end: usize) -> String {
    let kept = lines.iter().enumerate().map(|(index, line)| {
        if (start..end).contains(&index) {
            line.as_str()
        } else {
            ""
        }
    });
    kept.collect::<Vec<_>>().join("\n")
}

/// Linha de cada item da lista, contada do começo do arquivo.
fn item_lines(lines: &[String], start: usize, end: usize) -> Vec<usize> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let is_item = |line: &str| line.trim_start().starts_with("- ");
    let block = || (start + 1..end).filter(|&index| is_item(&lines[index]));
    let first = block().next().map(|index| indent(&lines[index]));
    block()
        .filter(|&index| Some(indent(&lines[index])) == first)
        .map(|index| index + 1)
        .collect()
}

fn records_of(value: &Value, lines: &[usize], key_line: usize) -> Result<Vec<Record>, Unreadable> {
    let Some(items) = value.as_array() else {
        return Err(Unreadable::at(key_line, format!("'{KEY}' sem lista")));
    };
    let mut records: Vec<Record> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let line = lines.get(index).copied().unwrap_or(key_line);
        let record = record_of(item).map_err(|problem| Unreadable::at(line, problem))?;
        if records
            .iter()
            .any(|known| known.definition == record.definition)
        {
            let problem = format!("'definition' repetida: {}", record.definition);
            return Err(Unreadable::at(line, problem));
        }
        records.push(record);
    }
    Ok(records)
}

fn record_of(item: &Value) -> Result<Record, String> {
    let map = item
        .as_object()
        .ok_or("item fora do formato 'campo: valor'")?;
    if let Some(name) = map.keys().find(|name| !FIELDS.contains(&name.as_str())) {
        return Err(format!("campo desconhecido '{name}'"));
    }
    required(map, "id")?;
    let status = required(map, "status")?;
    Ok(Record {
        status: Status::parse(&status).ok_or(format!("status desconhecido '{status}'"))?,
        definition: required(map, "definition")?,
        before_exit: code(map, "before_exit")?,
        before_at: text(map, "before_at")?,
        after_exit: code(map, "after_exit")?,
        after_at: text(map, "after_at")?,
        test_hash: text(map, "test_hash")?,
        test_changed: match text(map, "test_changed")?.as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(other) => {
                return Err(format!(
                    "'test_changed' precisa ser true ou false: '{other}'"
                ))
            }
        },
        delivery: text(map, "delivery")?,
    })
}

fn text(map: &Map<String, Value>, name: &str) -> Result<Option<String>, String> {
    match map.get(name) {
        None => Ok(None),
        Some(Value::String(value)) => {
            Ok(Some(value.clone()).filter(|value| !value.is_empty() && value != NULL))
        }
        Some(_) => Err(format!("'{name}' precisa ser um valor simples")),
    }
}

fn required(map: &Map<String, Value>, name: &str) -> Result<String, String> {
    text(map, name)?.ok_or(format!("falta o campo '{name}'"))
}

fn code(map: &Map<String, Value>, name: &str) -> Result<Option<i32>, String> {
    let parsed = |value: String| {
        let number = value.parse();
        number.map_err(|_| format!("'{name}' não é um número: '{value}'"))
    };
    text(map, name)?.map(parsed).transpose()
}
