//! O que o painel grava e lê de um caso manual além da CLI: a remoção de anexo, o andamento e o estado
//! atual (SPEC-135, RF-07, RF-10, CB-06, CB-11).

use std::collections::BTreeMap;

use super::evidence_marks::{known_items, Mark, MarkItem, MarkList, Marks};
use super::manual_attachment;
use super::manual_progress::{Before, Listed, Origin, Progress, Stage};
use super::manual_target::{Saved, Target, WriteError};
use super::task::normalized_reason;

const NOTHING: &str = "; nada foi gravado";

/// O caso como a tela o mostra.
pub(crate) struct CaseState {
    pub id: String,
    pub name: String,
    /// O que a próxima decisão precisa citar.
    pub sha256: String,
    pub progress: Progress,
    pub attachments: Vec<Listed>,
    pub discarded: Option<&'static str>,
}

fn is_listed(target: &Target, stage: Stage, file: &str) -> anyhow::Result<bool> {
    let progress = target.case.load()?.progress;
    let listed = target.case.attachments(&progress);
    let is_it = |item: &Listed| item.attachment.stage == stage && item.attachment.file == file;
    Ok(listed.iter().any(is_it))
}

pub(crate) fn remove(target: &Target, stage: Stage, file: &str) -> Result<Saved, WriteError> {
    if !is_listed(target, stage, file)? {
        return Err(WriteError::NotFound(format!(
            "'{file}' não é anexo deste caso{NOTHING}"
        )));
    }
    let round = target.begin_new_test()?;
    // O anexo que foi para a rodada é prova do teste anterior e já saiu do caso.
    if round.is_some() && !is_listed(target, stage, file)? {
        return Ok(Saved {
            round,
            discarded: None,
        });
    }
    let discarded = manual_attachment::remove(&target.case, stage, file, Origin::User)?;
    Ok(Saved { round, discarded })
}

/// Troca o andamento inteiro pelo enviado; sem item do `Antes:` no envio, o resultado de antes fica,
/// porque ele não pode ser refeito.
pub(crate) fn save(
    target: &Target,
    marks: &Marks,
    notes: &BTreeMap<String, String>,
) -> Result<Saved, WriteError> {
    if marks.items().next().is_some() {
        known_items(marks, &target.cited.label, target.items).map_err(WriteError::Invalid)?;
    }
    let notes = known_notes(target, notes)?;
    let has_before = marks.items().any(|item| item.list == MarkList::Before);
    let before = Before {
        marks: marks.only(is_before_result),
        missing_reason: String::new(),
    };
    let after = marks.only(|item, mark| !is_before_result(item, mark));
    let round = target.begin_new_test()?;
    let loaded = target.case.update(|progress| {
        progress.marks = after;
        progress.notes = notes;
        if !has_before {
            return Ok(());
        }
        if !before.is_pending(target.items.before) {
            progress.before.missing_reason.clear();
        }
        progress.before.marks = before.marks;
        Ok(())
    })?;
    Ok(Saved {
        round,
        discarded: loaded.discarded,
    })
}

/// `bloqueado` não é resultado: guardado como antes, ele liberaria o início da tarefa.
fn is_before_result(item: MarkItem, mark: Mark) -> bool {
    item.list == MarkList::Before && mark != Mark::Blocked
}

fn known_notes(
    target: &Target,
    notes: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, WriteError> {
    let is_known = |key: &str| {
        MarkItem::parse(key).is_some_and(|item| item.number <= target.items.of(item.list))
    };
    if let Some(key) = notes.keys().find(|key| !is_known(key)) {
        return Err(WriteError::Invalid(format!(
            "{}: não há o item '{key}' no roteiro; tire a nota dele{NOTHING}",
            target.cited.label
        )));
    }
    let lines = notes
        .iter()
        .map(|(key, note)| (key.clone(), normalized_reason(note)));
    Ok(lines.filter(|(_, note)| !note.is_empty()).collect())
}

pub(crate) fn state(target: &Target) -> Result<CaseState, WriteError> {
    let cited = &target.cited;
    let found = target
        .tasks
        .evidence_content(&cited.content, &target.dir, &cited.entry)?;
    let loaded = target.case.load()?;
    Ok(CaseState {
        id: cited.id.clone(),
        name: cited.entry.name.clone(),
        sha256: found.hashes.current,
        attachments: target.case.attachments(&loaded.progress),
        progress: loaded.progress,
        discarded: loaded.discarded,
    })
}
