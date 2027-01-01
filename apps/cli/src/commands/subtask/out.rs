//! Textos e JSON dos comandos de subtarefa (SPEC-116, RF-03, RNF-04).

use anyhow::Result;
use serde_json::{json, Value};

use super::definition::Proof;
use super::status::{self, TaskStage};
use super::store::{done_count, next, Progress, Status};
use crate::commands::cycle::outcome::{Exit, Outcome, StopKind};
use crate::commands::loops::subtask::Repeated;
use crate::commands::quick::task_ref;
use crate::commands::task::{escape_pipes, indented_tail};
use crate::support::strip_ansi;

const TAIL_LINES: usize = 30;
const LINE_MAX: usize = 200;
const HEADER: &str =
    "| ID | Título | Estado | Antes | Depois | Observação |\n|---|---|---|---|---|---|";
const BRIEF_ORDER: &str = "Uma por vez, na ordem: escreva o teste, rode o `red`, escreva o código e rode o `green`. Vale no lugar do item 3 do Roteiro.";

/// Os IDs da tarefa como aparecem no texto e como vão no comando.
pub(crate) struct Ids {
    pub(super) shown: String,
    pub(super) args: String,
    spec: String,
    task: String,
}

impl Ids {
    pub(crate) fn new(spec: &str, task: &str) -> Self {
        Self {
            shown: task_ref::joined(spec, task, "/"),
            args: task_ref::joined(spec, task, " "),
            spec: spec.to_string(),
            task: task.to_string(),
        }
    }

    pub(super) fn of<'a>(&'a self, subtask: &'a str) -> (&'a str, &'a str, &'a str) {
        (&self.spec, &self.task, subtask)
    }

    pub(super) fn command(&self, verb: &str) -> String {
        format!("vostok task subtask {verb} {}", self.args)
    }
}

/// `SUB-03 (em execução)`: a próxima e o status dela.
fn next_label(items: &[Progress], task: TaskStage) -> Option<String> {
    let index = items
        .iter()
        .position(|item| item.record.status != Status::Done)?;
    let label = status::of(items, index, task).label();
    Some(format!("{} ({label})", items[index].subtask.id))
}

/// O que falta para a tarefa seguir; `None` sem subtarefas ou com todas feitas.
pub(super) fn open_detail(items: &[Progress], task: TaskStage) -> Option<String> {
    let label = next_label(items, task)?;
    let (done, total) = (done_count(items), items.len());
    Some(format!("{done} de {total} prontas, falta {label}"))
}

/// O comando que move a próxima subtarefa; `None` sem subtarefas ou com todas feitas.
pub(super) fn next_command(items: &[Progress], ids: &Ids) -> Option<String> {
    next(items).map(|item| match item.record.status {
        Status::Red => ids.command("green"),
        _ => ids.command("red"),
    })
}

/// Resumo da tarefa no início da sessão; `None` sem subtarefas.
pub(crate) fn session_text(items: &[Progress], id: &str, task: TaskStage) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let count = format!("{id} {} de {}", done_count(items), items.len());
    Some(match next_label(items, task) {
        Some(label) => format!("{count}, próxima {label}"),
        None => format!("{count} prontas"),
    })
}

/// Bloco do briefing; `None` sem subtarefas.
pub(crate) fn brief_block(items: &[Progress], ids: &Ids, task: TaskStage) -> Option<String> {
    (!items.is_empty()).then(|| {
        let rows = table(items, 0..items.len(), task);
        let count = count_line(items);
        let next = next_step(items, ids);
        format!("# Subtarefas\n\n{rows}\n{count}\nPróximo: {next}\n\n{BRIEF_ORDER}\n")
    })
}

/// O que falta na tarefa em execução: a próxima subtarefa ou, com todas feitas, a conferência.
pub(super) fn next_step(items: &[Progress], ids: &Ids) -> String {
    let Some(item) = next(items) else {
        return format!("vostok task check {}", ids.args);
    };
    let id = &item.subtask.id;
    match (item.record.status, &item.subtask.proof) {
        (Status::Red, _) => format!("escrever o código mínimo e rodar {}", ids.command("green")),
        (_, Proof::Test { .. }) => {
            format!("escrever o teste da {id} e rodar {}", ids.command("red"))
        }
        (_, Proof::Check { .. }) => {
            format!("rodar {} antes de mudar a {id}", ids.command("red"))
        }
    }
}

pub(super) fn count_line(items: &[Progress]) -> String {
    format!(
        "Subtarefas: {} de {} prontas",
        done_count(items),
        items.len()
    )
}

/// Fim da saída da prova, sem cores e com as linhas longas cortadas.
pub(super) fn tail(output: &str) -> String {
    let cut = |line: &str| match line.char_indices().nth(LINE_MAX) {
        Some((end, _)) => format!("{}…\n", &line[..end]),
        None => format!("{line}\n"),
    };
    let text: String = strip_ansi(output).lines().map(cut).collect();
    indented_tail(text.as_bytes(), TAIL_LINES)
}

/// O motivo e o próximo passo da subtarefa recusada acima do limite.
pub(super) fn repeated_texts(id: &str, repeated: &Repeated, command: &str) -> (String, String) {
    let Repeated { count, limit, .. } = repeated;
    (
        format!("a {id} foi recusada {count} vezes seguidas (limite {limit})"),
        format!("mostrar a saída ao usuário e, com a decisão dele, ajustar a prova (skill adjust-task) ou rodar de novo {command}"),
    )
}

/// Resposta de um dos comandos. `only` é a posição da única subtarefa pedida no `show`.
pub(super) struct Report<'a> {
    pub(super) ids: &'a Ids,
    pub(super) items: &'a [Progress],
    pub(super) only: Option<usize>,
    pub(super) stop: Option<(StopKind, &'a str)>,
    pub(super) next: String,
    pub(super) task: TaskStage,
}

impl Report<'_> {
    /// Fecha a resposta em JSON ou, no texto, só com `Parar:` e `Próximo:`, e sai com o código dela.
    pub(super) fn finish(&self, json: bool) -> Result<()> {
        let outcome = Outcome::new(self.next.clone());
        let outcome = match self.stop {
            Some((kind, reason)) => outcome.stopped(kind, reason),
            None => outcome,
        };
        if !json {
            return outcome.finish(false);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&self.json(outcome.code()))?
        );
        match outcome.code() {
            0 => Ok(()),
            code => Err(anyhow::Error::new(Exit(code))),
        }
    }

    fn json(&self, code: u8) -> Value {
        let items: Vec<Value> = self
            .listed()
            .map(|index| item_json(self.items, index, self.task))
            .collect();
        json!({
            "tarefa": self.ids.shown,
            "prontas": done_count(self.items),
            "total": self.items.len(),
            "atual": next(self.items).map(|item| &item.subtask.id),
            "subtarefas": items,
            "parar": self.stop.map(|(_, reason)| reason),
            "proximo": self.next,
            "codigo": code,
        })
    }

    pub(super) fn print_table(&self) {
        println!("### Subtarefas: {}\n", self.ids.shown);
        let rows = table(self.items, self.listed(), self.task);
        println!("{rows}\n{}", count_line(self.items));
    }

    /// Posições, na lista inteira, das subtarefas mostradas.
    fn listed(&self) -> impl Iterator<Item = usize> {
        let only = self.only;
        (0..self.items.len()).filter(move |index| only.is_none_or(|only| only == *index))
    }
}

fn item_json(items: &[Progress], index: usize, task: TaskStage) -> Value {
    let item = &items[index];
    let kind = match item.subtask.proof {
        Proof::Test { .. } => "teste",
        Proof::Check { .. } => "prova",
    };
    json!({
        "id": item.subtask.id,
        "titulo": item.subtask.title,
        "descricao": item.subtask.description,
        "tipo": kind,
        "estado": status::of(items, index, task).as_str(),
        "etapa": status::step(items, index, task),
        "antes": item.record.before_exit,
        "depois": item.record.after_exit,
        "teste_mudou": item.record.test_changed,
    })
}

/// Cabeçalho e uma linha por subtarefa.
fn table(items: &[Progress], indices: impl Iterator<Item = usize>, task: TaskStage) -> String {
    let rows: String = indices
        .map(|index| format!("{}\n", row(items, index, task)))
        .collect();
    format!("{HEADER}\n{rows}")
}

fn row(items: &[Progress], index: usize, task: TaskStage) -> String {
    let item = &items[index];
    let record = &item.record;
    let status = status::of(items, index, task).label();
    let result = |code: Option<i32>| match code {
        None => "-".to_string(),
        Some(0) => "passou (0)".to_string(),
        Some(code) => format!("falhou ({code})"),
    };
    let note = if record.test_changed {
        "o teste mudou depois da falha"
    } else if record.before_exit == Some(0) {
        "já passava antes"
    } else {
        "-"
    };
    format!(
        "| {} | {} | {status} | {} | {} | {note} |",
        item.subtask.id,
        escape_pipes(&item.subtask.title),
        result(record.before_exit),
        result(record.after_exit)
    )
}
