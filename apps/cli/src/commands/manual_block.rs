//! Bloqueio de um caso de teste manual: o usuário não conseguiu testar, e isso não é defeito no código
//! (SPEC-135, RF-09, CB-10).

use std::path::Path;

use anyhow::{Error, Result};

use super::evidence_marks::{known_items, listed, Mark, MarkItems, Marks};
use super::manual_rounds::{await_user, remember_code};
use super::review_file::{ReviewMark, ReviewRecord};
use super::task::{
    is_task_folder, utc_now, ReviewAction, ReviewError, ReviewOrigin, ReviewRequest, Tasks,
};

const NOTHING: &str = "; nada foi registrado";
const REPLACED: &str = "o usuário bloqueou o caso";

/// Pedido do `--blocked`, como veio do comando.
pub(crate) struct BlockRequest<'a> {
    pub spec: &'a str,
    pub task: &'a str,
    pub evidence: &'a str,
    pub reason: Option<&'a str>,
    pub marks: Option<&'a str>,
}

pub(crate) fn run(tasks: &Tasks, request: &BlockRequest) -> Result<()> {
    let marks = request.marks.map(Marks::parse_option).transpose();
    let marks = marks.map_err(Error::msg)?;
    let (_, record, _) = tasks.record_review(&ReviewRequest {
        spec: request.spec,
        task: request.task,
        evidence: request.evidence,
        action: ReviewAction::Block,
        text: request.reason.unwrap_or_default(),
        marks: marks.as_ref(),
        origin: ReviewOrigin::Chat,
        expected_hash: None,
    })?;
    println!("{}", message(&record, request.task));
    Ok(())
}

pub(crate) fn message(record: &ReviewRecord, task: &str) -> String {
    format!(
        "{} {} bloqueada: {}. A {task} espera o usuário; não há o que corrigir no código.",
        record.id, record.name, record.text
    )
}

/// Mensagem do `--undo` de um bloqueio.
pub(crate) fn undone(record: &ReviewRecord) -> String {
    format!(
        "Bloqueio de {} {} retirado: {}. O caso volta a esperar o teste do usuário.",
        record.id, record.name, record.text
    )
}

/// Célula "Marcas" e texto do bloqueio, ou o motivo de não gravar nada.
pub(crate) fn settle(
    marks: Option<&Marks>,
    label: &str,
    items: MarkItems,
    text: String,
) -> Result<(String, String), String> {
    let Some(marks) = marks else {
        return Ok((String::new(), text));
    };
    known_items(marks, label, items)?;
    let failed = marks.failed();
    if !failed.is_empty() {
        return Err(format!(
            "{label}: bloqueio com falha nos itens: {}; use --rejected com as mesmas marcas{NOTHING}",
            listed(&failed)
        ));
    }
    let text = match marks.with(Mark::Blocked).as_slice() {
        [] => {
            return Err(format!(
                "{label}: nenhum item marcado como bloqueado; marque o que não pôde ser testado{NOTHING}"
            ))
        }
        [item] => format!("Item {item} bloqueado: {text}"),
        blocked => format!("Itens {} bloqueados: {text}", listed(blocked)),
    };
    Ok((marks.cell(), text))
}

fn is_manual_case(tasks: &Tasks, file: &Path, content: &str, name: &str) -> Result<bool> {
    let kind = tasks.manual_kind();
    let entries = tasks.evidence_entries(content)?;
    let manual = |entry: &super::task::EvidenceEntry| entry.name == name && entry.kind == kind;
    Ok(is_task_folder(file) && entries.iter().any(manual))
}

pub(crate) fn require_manual(
    tasks: &Tasks,
    file: &Path,
    content: &str,
    name: &str,
) -> Result<(), ReviewError> {
    if is_manual_case(tasks, file, content, name)? {
        return Ok(());
    }
    Err(ReviewError::NotReviewable(format!(
        "'{name}': só a evidência manual de uma tarefa em pasta pode ficar bloqueada{NOTHING}"
    )))
}

/// O que é gravado antes da recusa ou do bloqueio de um caso manual. No bloqueio, a tarefa deixa de poder
/// ser finalizada antes de o aceite cair, para uma queda no meio não a deixar concluir. O aceite que vira bloqueio ganha a
/// retirada porque uma versão antiga do vostok ignora a linha `bloqueada` e leria o aceite.
pub(crate) fn before_decision(
    tasks: &Tasks,
    file: &Path,
    record: &ReviewRecord,
    previous: Option<&ReviewRecord>,
) -> Result<()> {
    let sends_back = matches!(record.mark, ReviewMark::Rejected | ReviewMark::Blocked);
    if !sends_back || !is_manual_case(tasks, file, &tasks.review_content(file)?, &record.name)? {
        return Ok(());
    }
    remember_code(tasks, file, &record.name)?;
    if record.mark == ReviewMark::Blocked {
        await_user(tasks, file, "caso de teste manual bloqueado")?;
    }
    let accepted = previous.filter(|last| last.mark == ReviewMark::Accepted);
    let (ReviewMark::Blocked, Some(accepted)) = (record.mark, accepted) else {
        return Ok(());
    };
    tasks.append_review(
        file,
        ReviewRecord {
            mark: ReviewMark::Withdrawn,
            date: utc_now(),
            text: REPLACED.to_string(),
            marks: String::new(),
            ..accepted.clone()
        },
    )
}
