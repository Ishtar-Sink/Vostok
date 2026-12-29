//! Plano do lote de conferência: a ação e a ordem de cada tarefa citada pelo `task reviews`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::commands::manual_pending::{plan_text, Waiting, Waits};
use crate::commands::shown_version;
use crate::commands::task::{escape_pipes, evidence_id, id_list, status_of, task_id_of, Tasks};

const FINALIZE: &str = "finalizar";
const FIX: &str = "corrigir";
const ASK: &str = "perguntar";
const WAIT: &str = "aguardar";
const OUTSIDE: &str = "fora do lote";

const EMPTY_LOT: &str = "Nenhuma tarefa no lote.";
const QUESTION_FOOTER: &str =
    "Depois da resposta do usuário, rode vostok task reviews de novo para refazer o plano.";
const MISSING_TASK: &str = "não existe";
const ACCEPTED_REASON: &str = "evidências aceitas";

enum Decision {
    Accepted,
    Rejected {
        rejected: Vec<String>,
        /// O que mais falta na tarefa; vazio sem nada.
        rest: String,
    },
    /// O usuário ainda tem o que conferir ou testar.
    Pending(String),
    /// Só casos que o usuário não consegue testar agora.
    Blocked(String),
    Outside,
}

struct Entry {
    id: String,
    status: String,
    decision: Decision,
    closing: Vec<(String, String)>,
}

struct Row {
    order: Option<usize>,
    id: String,
    action: &'static str,
    reason: String,
}

fn decision_of(tasks: &Tasks, file: &Path) -> Result<Decision> {
    if !tasks.reviewing_status(file) {
        return Ok(Decision::Outside);
    }
    let (mut rejected, mut waiting) = (Vec::new(), Vec::new());
    for (index, state) in tasks.evidence_review_list(file)?.iter().enumerate() {
        match state.status {
            "recusada" => rejected.push(evidence_id(index)),
            _ => waiting.extend(Waiting::of_state(index, state)),
        }
    }
    let rest = rest_of(&waiting);
    Ok(if !rejected.is_empty() {
        Decision::Rejected { rejected, rest }
    } else if waiting.is_empty() {
        Decision::Accepted
    } else if waiting
        .iter()
        .all(|case| matches!(case.waits, Waits::Blocked(_)))
    {
        Decision::Blocked(rest)
    } else {
        Decision::Pending(rest)
    })
}

/// `a conferir: EV-01; falta testar: EV-02; bloqueada: EV-03 (motivo)`, só com o que houver.
fn rest_of(waiting: &[Waiting]) -> String {
    let to_review: Vec<String> = waiting
        .iter()
        .filter(|case| case.waits == Waits::Review)
        .map(|case| case.id.clone())
        .collect();
    let mut parts = Vec::new();
    if !to_review.is_empty() {
        parts.push(format!("a conferir: {}", joined(&to_review)));
    }
    parts.push(plan_text(waiting));
    parts.retain(|part| !part.is_empty());
    parts.join("; ")
}

fn closing_of(tasks: &Tasks, spec: &str, file: &Path) -> Vec<(String, String)> {
    id_list(file, "closes_after")
        .into_iter()
        .filter_map(|id| {
            let target = tasks.task_file(spec, &id);
            if !target.exists() {
                return Some((id, MISSING_TASK.to_string()));
            }
            let status = status_of(&target);
            (!tasks.status.closed(&status)).then_some((id, status))
        })
        .collect()
}

/// Tira de `finalizable` as tarefas que esperam algo fora dele, até estabilizar.
fn split_waiting(entries: &[Entry], finalizable: &mut BTreeSet<String>) -> Vec<Row> {
    let mut waiting = Vec::new();
    loop {
        let blocked = entries.iter().find(|entry| {
            finalizable.contains(&entry.id)
                && entry
                    .closing
                    .iter()
                    .any(|(id, _)| !finalizable.contains(id))
        });
        let Some(entry) = blocked else {
            return waiting;
        };
        let reasons: Vec<String> = entry
            .closing
            .iter()
            .filter(|(id, _)| !finalizable.contains(id))
            .map(|(id, status)| format!("{id} ({status})"))
            .collect();
        finalizable.remove(&entry.id);
        waiting.push(Row {
            order: None,
            id: entry.id.clone(),
            action: WAIT,
            reason: format!("espera {}", reasons.join(", ")),
        });
    }
}

/// Ordena as tarefas para cada uma vir depois das que ela espera na lista, com a ordem recebida como desempate; o resto é ciclo.
pub(super) fn dependency_order(items: &[(String, Vec<String>)]) -> (Vec<String>, Vec<String>) {
    let listed = |id: &String| items.iter().any(|(item, _)| item == id);
    let mut ordered: Vec<String> = Vec::new();
    let mut remaining: Vec<&(String, Vec<String>)> = items.iter().collect();
    while let Some(position) = remaining
        .iter()
        .position(|(_, waits)| waits.iter().all(|id| !listed(id) || ordered.contains(id)))
    {
        ordered.push(remaining.remove(position).0.clone());
    }
    let cycle = remaining.iter().map(|(id, _)| id.clone()).collect();
    (ordered, cycle)
}

fn finalizable_items(
    entries: &[Entry],
    finalizable: &BTreeSet<String>,
) -> Vec<(String, Vec<String>)> {
    entries
        .iter()
        .filter(|entry| finalizable.contains(&entry.id))
        .map(|entry| {
            let closing = entry.closing.iter().map(|(id, _)| id.clone()).collect();
            (entry.id.clone(), closing)
        })
        .collect()
}

fn joined(ids: &[String]) -> String {
    ids.join(", ")
}

fn plan(mut entries: Vec<Entry>) -> Vec<Row> {
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let mut finalizable: BTreeSet<String> = entries
        .iter()
        .filter(|entry| matches!(entry.decision, Decision::Accepted))
        .map(|entry| entry.id.clone())
        .collect();
    let mut unnumbered = split_waiting(&entries, &mut finalizable);
    let (ordered, cycle) = dependency_order(&finalizable_items(&entries, &finalizable));
    for id in &cycle {
        unnumbered.push(Row {
            order: None,
            id: id.clone(),
            action: WAIT,
            reason: format!("closes_after em ciclo: {}", joined(&cycle)),
        });
    }
    let mut numbered = Vec::new();
    for id in &ordered {
        let closing: Vec<String> = entries
            .iter()
            .find(|entry| &entry.id == id)
            .map(|entry| entry.closing.iter().map(|(id, _)| id.clone()).collect())
            .unwrap_or_default();
        let after = if closing.is_empty() {
            String::new()
        } else {
            format!("; depois de {}", joined(&closing))
        };
        numbered.push(Row {
            order: Some(numbered.len() + 1),
            id: id.clone(),
            action: FINALIZE,
            reason: format!("{ACCEPTED_REASON}{after}"),
        });
    }
    for entry in &entries {
        match &entry.decision {
            Decision::Accepted => {}
            Decision::Rejected { rejected, rest } => {
                let separator = if rest.is_empty() { "" } else { "; " };
                numbered.push(Row {
                    order: Some(numbered.len() + 1),
                    id: entry.id.clone(),
                    action: FIX,
                    reason: format!("recusada: {}{separator}{rest}", joined(rejected)),
                });
            }
            Decision::Pending(reason) => unnumbered.push(Row {
                order: None,
                id: entry.id.clone(),
                action: ASK,
                reason: reason.clone(),
            }),
            Decision::Blocked(reason) => unnumbered.push(Row {
                order: None,
                id: entry.id.clone(),
                action: WAIT,
                reason: reason.clone(),
            }),
            Decision::Outside => unnumbered.push(Row {
                order: None,
                id: entry.id.clone(),
                action: OUTSIDE,
                reason: format!("status {}", entry.status),
            }),
        }
    }
    unnumbered.sort_by(|a, b| a.id.cmp(&b.id));
    numbered.extend(unnumbered);
    numbered
}

fn render(spec: &str, rows: &[Row]) -> String {
    let mut text = format!(
        "\n### Plano do lote da {spec}\n\n| Ordem | Tarefa | Ação | Motivo |\n|---|---|---|---|\n"
    );
    for row in rows {
        let order = row.order.map_or("-".to_string(), |order| order.to_string());
        text.push_str(&format!(
            "| {order} | {} | {} | {} |\n",
            row.id,
            row.action,
            escape_pipes(&row.reason)
        ));
    }
    if rows.iter().any(|row| row.action == ASK) {
        text.push_str(&format!("\n{QUESTION_FOOTER}\n"));
    }
    text
}

pub(crate) fn section(tasks: &Tasks, spec: &str, files: &[PathBuf]) -> Result<String> {
    if files.is_empty() {
        return Ok(format!("\n### Plano do lote da {spec}\n\n{EMPTY_LOT}\n"));
    }
    let entries = files
        .iter()
        .map(|file| {
            Ok(Entry {
                id: task_id_of(file),
                status: status_of(file),
                decision: decision_of(tasks, file)?,
                closing: closing_of(tasks, spec, file),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut text = render(spec, &plan(entries));
    for file in files.iter().filter(|file| tasks.reviewing_status(file)) {
        if let Some(version) = tasks.evidence_version(file)? {
            let line = shown_version::version_line(&version);
            text.push_str(&format!("{line} ({})\n", task_id_of(file)));
        }
    }
    Ok(text)
}
