//! Campos das subtarefas na API do painel: a lista no detalhe e o progresso no resumo (SPEC-116, RF-17).

use serde_json::{json, Value};

use crate::commands::subtask::definition::Proof;
use crate::commands::subtask::store::{self, Progress};

/// `,"subtasks":{...}` com quantas estão feitas e o total; vazio sem subtarefas.
pub(super) fn summary_field(items: &[Progress]) -> String {
    if items.is_empty() {
        return String::new();
    }
    field(json!({ "done": store::done_count(items), "total": items.len() }))
}

/// `,"subtasks":{...}` com o progresso, a próxima e cada subtarefa; vazio sem subtarefas.
pub(super) fn detail_field(items: &[Progress]) -> String {
    if items.is_empty() {
        return String::new();
    }
    field(json!({
        "done": store::done_count(items),
        "total": items.len(),
        "current": store::next(items).map(|item| &item.subtask.id),
        "items": items.iter().map(item_json).collect::<Vec<_>>(),
    }))
}

fn item_json(item: &Progress) -> Value {
    let (kind, reason) = match &item.subtask.proof {
        Proof::Test { .. } => ("teste", None),
        Proof::Check { reason, .. } => ("prova", Some(reason)),
    };
    json!({
        "id": item.subtask.id,
        "title": item.subtask.title,
        "kind": kind,
        "status": item.record.status.as_str(),
        "before_exit": item.record.before_exit,
        "after_exit": item.record.after_exit,
        "test_changed": item.record.test_changed,
        "reason": reason,
    })
}

fn field(value: Value) -> String {
    format!(",\"subtasks\":{value}")
}
