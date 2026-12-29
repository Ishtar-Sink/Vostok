//! Registro completo de um caso manual, com o resultado, as rodadas e os anexos, para os documentos
//! finais e as evidências guardadas no projeto (SPEC-135, RF-19).

use std::path::Path;

use anyhow::Result;

use super::evidence_marks::Marks;
use super::manual_progress::{Attachment, Case, Listed, FOLDER};
use super::manual_report::{self, decision_of, CaseResult, CaseView};
use super::manual_round_file::{rounds, Round};
use super::quick::task_ref::{joined, spec_of};
use super::review_file::{ReviewMark, ReviewRecord};
use super::review_hash::hash_with_lost_files;
use super::task::{is_task_folder, task_id_of, Tasks};

const UNTESTED: &str = "caso manual sem resultado que valha";

pub(crate) struct CaseRecord {
    pub(crate) view: CaseView,
    pub(crate) rounds: Vec<Round>,
    /// Há arquivo no lugar da evidência manual sem anexos.
    pub(crate) has_old_file: bool,
    unreadable: Option<String>,
}

/// Casos da tarefa. Fica de fora o que só tem o arquivo no lugar antigo, que segue como antes de haver
/// roteiro e anexos; a tarefa em arquivo único não tem casos.
pub(crate) fn records(tasks: &Tasks, file: &Path) -> Result<Vec<CaseRecord>> {
    if !is_task_folder(file) {
        return Ok(Vec::new());
    }
    let content = tasks.review_content(file)?;
    let manual = tasks.evidence_kinds().manual;
    let entries = tasks.evidence_entries(&content)?;
    if entries.iter().all(|entry| entry.kind != manual) {
        return Ok(Vec::new());
    }
    let dir = tasks.evidence_dir(file)?;
    let mut found = Vec::new();
    let reviews = tasks.reviews(file, &content)?;
    for mut view in manual_report::cases(tasks, file)? {
        let case = tasks.manual_case(&content, &dir, &view.name)?;
        restore_decision(&mut view, &case, &reviews)?;
        let has_old_file = case.legacy_path().is_file();
        let mut unreadable = view.unreadable().map(str::to_string);
        let mut kept = Vec::new();
        if unreadable.is_none() {
            match rounds(&case) {
                Ok(found) => kept = found,
                Err(error) => unreadable = Some(format!("{error:#}")),
            }
        }
        found.push(CaseRecord {
            view,
            rounds: kept,
            has_old_file,
            unreadable,
        });
    }
    found.retain(|record| !record.is_old_format());
    Ok(found)
}

/// O anexo que sumiu do disco depois da decisão não a desfaz: o resultado já foi dado.
fn restore_decision(view: &mut CaseView, case: &Case, reviews: &[ReviewRecord]) -> Result<()> {
    let standing = &mut view.standing;
    let is_lost = |listed: &Listed| !listed.path.is_file();
    if standing.result != CaseResult::Missing || !standing.attachments.iter().any(is_lost) {
        return Ok(());
    }
    let hashes = hash_with_lost_files(case, &standing.attachments)?;
    let Some(record) = decision_of(reviews, &view.name, &hashes) else {
        return Ok(());
    };
    standing.result = record.mark.into();
    standing.reason = record.text.clone();
    standing.decided_at = record.date.clone();
    standing.marks = Marks::parse_cell(&record.marks).unwrap_or_default();
    Ok(())
}

/// Comando que mostra o roteiro dos casos da tarefa.
pub(crate) fn command(file: &Path) -> String {
    let ids = joined(&spec_of(file), &task_id_of(file), " ");
    format!("vostok task manual {ids}")
}

/// Lugar do anexo dentro da pasta das evidências.
pub(crate) fn place(name: &str, attachment: &Attachment) -> String {
    format!("{FOLDER}/{name}/{}", stage_path(attachment))
}

/// `antes/01-a.png` ou `depois/01-a.png`.
pub(crate) fn stage_path(attachment: &Attachment) -> String {
    format!("{}/{}", attachment.stage.folder(), attachment.file)
}

impl From<ReviewMark> for CaseResult {
    fn from(decision: ReviewMark) -> Self {
        match decision {
            ReviewMark::Accepted => Self::Passed,
            ReviewMark::Blocked => Self::Blocked,
            _ => Self::Failed,
        }
    }
}

impl CaseRecord {
    fn is_old_format(&self) -> bool {
        self.has_old_file
            && !self.view.has_script
            && self.unreadable.is_none()
            && self.rounds.is_empty()
            && self.attachments().next().is_none()
    }

    pub(crate) fn unreadable(&self) -> Option<&str> {
        self.unreadable.as_deref()
    }

    /// O que impede o caso de valer como prova.
    pub(crate) fn problem(&self) -> Option<String> {
        let untested = self.view.standing.result == CaseResult::Missing;
        let missing = untested.then(|| UNTESTED.to_string());
        self.unreadable.clone().or(missing)
    }

    /// Resultado e quando foi decidido: `passou em 2026-12-29T10:00:00Z`.
    pub(crate) fn outcome(&self) -> String {
        let standing = &self.view.standing;
        let result = standing.result.text();
        if standing.decided_at.is_empty() {
            return result.to_string();
        }
        format!("{result} em {}", standing.decided_at)
    }

    /// Anexos do teste atual, sem o arquivo do lugar antigo.
    pub(crate) fn attachments(&self) -> impl Iterator<Item = &Listed> {
        let all = self.view.standing.attachments.iter();
        all.filter(|listed| !listed.legacy)
    }

    pub(crate) fn round_lines(&self) -> Vec<String> {
        if self.rounds.is_empty() {
            return Vec::new();
        }
        let title = std::iter::once("Rodadas anteriores:".to_string());
        title.chain(self.rounds.iter().flat_map(lines_of)).collect()
    }

    /// O caso, os anexos e as rodadas, como no `vostok task manual`.
    pub(crate) fn text(&self) -> String {
        let case = manual_report::text(std::slice::from_ref(&self.view), None);
        let rounds = self.round_lines();
        if rounds.is_empty() {
            return format!("{case}\n");
        }
        format!("{case}\n\n{}\n", rounds.join("\n"))
    }
}

fn lines_of(round: &Round) -> Vec<String> {
    let mut first = format!(
        "Rodada {}: {} em {}",
        round.number, round.result, round.date
    );
    if !round.text.is_empty() {
        first.push_str(&format!(": {}", round.text));
    }
    let mut lines = vec![first];
    let marks = [round.before.marks.cell(), round.marks.cell()];
    let marks: Vec<&str> = marks.iter().map(String::as_str).collect();
    let marks = marks.join(" ");
    if !marks.trim().is_empty() {
        lines.push(format!("Marcas: {}", marks.trim()));
    }
    let notes = round.notes.iter();
    lines.extend(notes.map(|(item, note)| format!("Nota de {item}: {note}")));
    let files = round.attachments.iter();
    let files: Vec<String> = files.map(|kept| stage_path(&kept.attachment)).collect();
    let files = if files.is_empty() {
        "nenhum".to_string()
    } else {
        files.join(", ")
    };
    lines.push(format!("Anexos: {files}"));
    lines
}
