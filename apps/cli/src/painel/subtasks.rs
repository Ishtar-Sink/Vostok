//! Campos das subtarefas na API do painel: a lista no detalhe e o progresso no resumo (SPEC-136, RF-09).

use serde_json::{json, Value};

use crate::commands::subtask::card;
use crate::commands::subtask::definition::Proof;
use crate::commands::subtask::status::{self, TaskStage};
use crate::commands::subtask::store::{self, Progress};

/// `,"subtasks":{...}` com quantas estão feitas, o total e a lista curta; vazio sem subtarefas.
pub(super) fn summary_field(items: &[Progress], stage: TaskStage) -> String {
    if items.is_empty() {
        return String::new();
    }
    field(json!({
        "done": store::done_count(items),
        "total": items.len(),
        "items": (0..items.len()).map(|index| brief_json(items, index, stage)).collect::<Vec<_>>(),
    }))
}

/// `,"subtasks":{...}` com o progresso, a próxima e cada subtarefa; vazio sem subtarefas.
pub(super) fn detail_field(items: &[Progress], stage: TaskStage) -> String {
    if items.is_empty() {
        return String::new();
    }
    field(json!({
        "done": store::done_count(items),
        "total": items.len(),
        "current": store::next(items).map(|item| &item.subtask.id),
        "items": (0..items.len()).map(|index| item_json(items, index, stage)).collect::<Vec<_>>(),
    }))
}

fn brief_json(items: &[Progress], index: usize, stage: TaskStage) -> Value {
    let subtask = &items[index].subtask;
    json!({
        "id": subtask.id,
        "title": subtask.title,
        "status": status::of(items, index, stage).as_str(),
    })
}

fn item_json(items: &[Progress], index: usize, stage: TaskStage) -> Value {
    let Progress { subtask, record } = &items[index];
    let (kind, reason) = match &subtask.proof {
        Proof::Test { .. } => ("teste", None),
        Proof::Check { reason, .. } => ("prova", Some(reason)),
    };
    let steps: Vec<String> = subtask
        .step_texts
        .iter()
        .map(|block| card::step_text(block))
        .collect();
    json!({
        "id": subtask.id,
        "title": subtask.title,
        "description": subtask.description,
        "kind": kind,
        "status": status::of(items, index, stage).as_str(),
        "stage": status::step(items, index, stage),
        "command": subtask.proof.command(),
        "steps": steps,
        "before_exit": record.before_exit,
        "after_exit": record.after_exit,
        "test_changed": record.test_changed,
        "reason": reason,
        "delivery": record.delivery,
        "started_at": record.before_at,
        "done_at": record.after_at,
    })
}

fn field(value: Value) -> String {
    format!(",\"subtasks\":{value}")
}
