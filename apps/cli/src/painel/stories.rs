//! As histórias na API do painel: o resumo na visão e o detalhe na página da spec (SPEC-115, RF-31 a
//! RF-36). Só leitura.

use std::path::Path;

use anyhow::Result;
use serde_json::{json, Map, Value};

use super::read::{estado_pairs, pair_value, task_dirs};
use crate::commands::story::content::Decision;
use crate::commands::story::plan_map::Criterion;
use crate::commands::story::proofs::{Proof, Sheet};
use crate::commands::story::state::{Board, Member, Standing};
use crate::commands::task::Tasks;
use crate::commands::task_delivery;
use crate::harness::Harness;

/// O campo das histórias no item da spec da visão; não lê evidências.
pub(super) fn overview_field(harness: &Harness, spec_id: &str, tasks_dir: &Path) -> String {
    field(harness, spec_id, tasks_dir, |tasks, board, story| {
        Ok(summary(tasks, board, story))
    })
}

/// O mesmo campo na página da spec, com tudo de cada história.
pub(super) fn detail_field(harness: &Harness, spec_id: &str, tasks_dir: &Path) -> String {
    field(harness, spec_id, tasks_dir, story_value)
}

type Item = fn(&Tasks, &Board, &Standing) -> Result<Map<String, Value>>;

/// `,"stories":[...]` na ordem do mapa, ou `,"stories_error":"..."` quando um arquivo não pode ser lido.
/// Vazio sem tarefa em história: um defeito numa spec antiga não cria campo nela.
fn field(harness: &Harness, spec_id: &str, tasks_dir: &Path, item: Item) -> String {
    if !has_stories(tasks_dir) {
        return String::new();
    }
    let values = || -> Result<Vec<Value>> {
        let tasks = Tasks::new(harness.clone())?;
        let board = Board::of_dir(&tasks, spec_id, tasks_dir)?;
        let values = board.stories.iter();
        values
            .map(|story| Ok(Value::Object(item(&tasks, &board, story)?)))
            .collect()
    };
    match values() {
        Ok(values) => format!(",\"stories\":{}", Value::Array(values)),
        Err(error) => format!(",\"stories_error\":{}", json!(format!("{error:#}"))),
    }
}

fn has_stories(tasks_dir: &Path) -> bool {
    let dirs = task_dirs(tasks_dir);
    dirs.iter().any(|dir| !story_of(dir).is_empty())
}

/// A história da tarefa em pasta; vazia na avulsa.
pub(super) fn story_of(dir: &Path) -> String {
    pair_value(&estado_pairs(&dir.join("estado.yml")), "story")
}

fn summary(tasks: &Tasks, board: &Board, standing: &Standing) -> Map<String, Value> {
    let record = &standing.record;
    let members = standing.members.iter();
    let done = members.clone().filter(|m| m.status == tasks.status.done);
    let counted = members.filter(|member| !member.cancelled);
    object(json!({
        "id": record.id,
        "title": record.title,
        "state": standing.state.as_str(),
        "order": record.order,
        "done": done.count(),
        "total": counted.count(),
        "depends_on": record.depends,
        "current": board.current.as_ref() == Some(&record.id),
    }))
}

/// Uma história inteira: o resumo, o que ela promete, as provas, as decisões e o que impede o aceite.
pub(super) fn story_value(
    tasks: &Tasks,
    board: &Board,
    standing: &Standing,
) -> Result<Map<String, Value>> {
    let sheet = Sheet::of(tasks, standing)?;
    let record = &standing.record;
    let mut value = summary(tasks, board, standing);
    value.extend(object(json!({
        "value": record.value,
        "criteria": list(&record.criteria, |row| criterion(&sheet, row)),
        "tasks": list(&standing.members, member),
        "evidences": list(&sheet.proofs, evidence),
        "to_look": list(sheet.unseen(), to_look),
        "decisions": list(&record.decisions, decision),
        "version": sheet.version,
        "blockers": sheet.blockers(standing),
        "resume_phrase": format!("continue a condução da {}", board.spec_id),
    })));
    Ok(value)
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn list<T>(items: impl IntoIterator<Item = T>, value: impl Fn(T) -> Value) -> Vec<Value> {
    items.into_iter().map(value).collect()
}

fn criterion(sheet: &Sheet, row: &Criterion) -> Value {
    let test = |id: &String| {
        let proofs = sheet
            .proofs
            .iter()
            .filter(|proof| proof.covers.contains(id));
        let evidences = list(
            proofs,
            |proof| json!({ "task": proof.task, "id": proof.id }),
        );
        json!({ "id": id, "evidences": evidences })
    };
    json!({
        "given": row.given,
        "when": row.when,
        "then": row.then,
        "tests": list(&row.tests, test),
    })
}

fn member(member: &Member) -> Value {
    let [executed, problems] = task_delivery::outcome(&member.folder);
    json!({
        "id": member.id,
        "title": member.title,
        "status": member.status,
        "covers": member.covers,
        "cancel_reason": member.cancel_reason,
        "executed": executed,
        "problems": problems,
    })
}

fn evidence(proof: &Proof) -> Value {
    json!({
        "task": proof.task,
        "id": proof.id,
        "file": proof.file,
        "title": proof.title,
        "kind": proof.kind,
        "covers": proof.covers,
        "situation": proof.situation.as_str(),
    })
}

fn to_look(proof: &Proof) -> Value {
    json!({ "task": proof.task, "id": proof.id, "title": proof.title })
}

fn decision(decision: &Decision) -> Value {
    json!({
        "result": decision.result.as_str(),
        "at": decision.at,
        "version": decision.version,
        "origin": decision.origin,
        "words": decision.words,
        "tasks": decision.tasks,
    })
}
