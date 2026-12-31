//! Textos e JSON dos comandos de subtarefa (SPEC-116, RF-03, RNF-04).

use anyhow::Result;
use serde_json::{json, Value};

use super::definition::Proof;
use super::store::{done_count, next, Progress, Status};
use crate::commands::cycle::outcome::{Exit, Outcome, StopKind};
use crate::commands::quick::task_ref;
use crate::commands::task::{escape_pipes, indented_tail};
use crate::support::strip_ansi;

const TAIL_LINES: usize = 30;
const LINE_MAX: usize = 200;
const HEADER: &str =
    "| ID | Título | Estado | Antes | Depois | Observação |\n|---|---|---|---|---|---|";

/// Os IDs da tarefa como aparecem no texto e como vão no comando.
pub(super) struct Ids {
    pub(super) shown: String,
    pub(super) args: String,
}

impl Ids {
    pub(super) fn new(spec: &str, task: &str) -> Self {
        Self {
            shown: task_ref::joined(spec, task, "/"),
            args: task_ref::joined(spec, task, " "),
        }
    }

    pub(super) fn command(&self, verb: &str) -> String {
        format!("vostok task subtask {verb} {}", self.args)
    }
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

/// Resposta de um dos comandos. `only` é a posição da única subtarefa pedida no `show`.
pub(super) struct Report<'a> {
    pub(super) ids: &'a Ids,
    pub(super) items: &'a [Progress],
    pub(super) only: Option<usize>,
    pub(super) stop: Option<&'a str>,
    pub(super) next: String,
}

impl Report<'_> {
    /// Fecha a resposta em JSON ou, no texto, só com `Parar:` e `Próximo:`, e sai com o código dela.
    pub(super) fn finish(&self, json: bool) -> Result<()> {
        let outcome = Outcome::new(self.next.clone());
        let outcome = match self.stop {
            Some(reason) => outcome.stopped(StopKind::Agent, reason),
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
        let items: Vec<Value> = self.listed().map(item_json).collect();
        json!({
            "tarefa": self.ids.shown,
            "prontas": done_count(self.items),
            "total": self.items.len(),
            "atual": next(self.items).map(|item| &item.subtask.id),
            "subtarefas": items,
            "parar": self.stop,
            "proximo": self.next,
            "codigo": code,
        })
    }

    pub(super) fn print_table(&self) {
        println!("### Subtarefas: {}\n\n{HEADER}", self.ids.shown);
        for item in self.listed() {
            println!("{}", row(item));
        }
        println!("\n{}", count_line(self.items));
    }

    fn listed(&self) -> impl Iterator<Item = &Progress> {
        let wanted = |index: usize| self.only.is_none_or(|only| only == index);
        let items = self.items.iter().enumerate();
        items
            .filter(move |(index, _)| wanted(*index))
            .map(|(_, item)| item)
    }
}

fn item_json(item: &Progress) -> Value {
    let kind = match item.subtask.proof {
        Proof::Test { .. } => "teste",
        Proof::Check { .. } => "prova",
    };
    json!({
        "id": item.subtask.id,
        "titulo": item.subtask.title,
        "tipo": kind,
        "estado": item.record.status.as_str(),
        "antes": item.record.before_exit,
        "depois": item.record.after_exit,
        "teste_mudou": item.record.test_changed,
    })
}

fn row(item: &Progress) -> String {
    let record = &item.record;
    let status = match record.status {
        Status::Pending => "a fazer",
        Status::Red => "código a escrever",
        Status::Done => "feita",
    };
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
