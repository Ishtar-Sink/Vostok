//! `question list`: o estado de cada pergunta do escopo e a próxima sem resposta.

use anyhow::Result;
use serde_json::{json, Value};

use super::inherited;
use super::state::{self, State, Status};
use super::store::{Question, QuestionFile};
use crate::commands::decision_answer::ensure_scope;
use crate::commands::task::is_spec_id;
use crate::harness::Harness;

const NONE_LABEL: &str = "nenhuma";

struct Row {
    id: String,
    title: String,
    state: &'static str,
    reason: String,
    mark: String,
}

impl Row {
    fn new(id: String, question: &Question, status: &Status) -> Row {
        Row {
            id,
            title: question.draft.titulo.clone(),
            state: status.state.key(),
            reason: status.reason.clone(),
            mark: state::answer_mark(question).unwrap_or_default(),
        }
    }

    fn line(&self) -> String {
        let mut line = format!("{} [{}] {}", self.id, self.state, self.title);
        if !self.mark.is_empty() {
            line.push_str(&format!(" | resposta: {}", self.mark));
        }
        if !self.reason.is_empty() {
            line.push_str(&format!(" | {}", self.reason));
        }
        line
    }

    fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "titulo": self.title,
            "estado": self.state,
            "motivo": self.reason,
            "resposta": self.mark,
        })
    }
}

pub fn run(harness: &Harness, scope: &str, json: bool) -> Result<()> {
    ensure_scope(harness, scope)?;
    let file = QuestionFile::load(harness, scope)?;
    let statuses = state::statuses(&file.questions);
    let pending: Vec<&str> = file
        .questions
        .iter()
        .zip(&statuses)
        .filter(|(_, status)| status.state == State::Pending)
        .map(|(question, _)| question.id.as_str())
        .collect();
    let next = pending.first().copied();
    let rows: Vec<Row> = file
        .questions
        .iter()
        .zip(&statuses)
        .map(|(question, status)| Row::new(question.id.clone(), question, status))
        .collect();
    let inherited: Vec<Row> = match is_spec_id(scope) {
        true => inherited::for_spec(harness, scope)?
            .iter()
            .map(|item| Row::new(item.id.clone(), &item.question, &item.status))
            .collect(),
        false => Vec::new(),
    };
    if json {
        let document = json!({
            "escopo": scope,
            "total": rows.len(),
            "pendentes": pending.len(),
            "proxima": next,
            "perguntas": rows.iter().map(Row::to_value).collect::<Vec<_>>(),
            "herdadas": inherited.iter().map(Row::to_value).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    println!(
        "{scope}: {} perguntas, {} pendentes (próxima: {})",
        rows.len(),
        pending.len(),
        next.unwrap_or(NONE_LABEL)
    );
    for row in rows.iter().chain(&inherited) {
        println!("{}", row.line());
    }
    Ok(())
}
