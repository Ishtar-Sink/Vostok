//! Formato do conferencias.md da tarefa em pasta: uma linha por decisão sobre uma evidência, valendo a
//! última de cada arquivo, e a versão das evidências mostrada ao usuário (SPEC-105, RF-39, RNF-04;
//! SPEC-110, RF-12, RF-17).

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::evidence_marks::Marks;
use super::oracle::standing::Demand;
use super::quick::{aval::require_autonomy, task_ref};
use super::review_hash::ContentState;
use super::shown_version;
use super::task::{
    escape_pipes, is_evidence_id, is_task_folder, is_valid_evidence_name, read, record_cells,
    task_id_of, utc_now, ReviewOrigin, Tasks, REMOVED_ID, REVIEWS_FILE,
};

const REVIEWS_HEADER: &str =
    "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewMark {
    Accepted,
    Rejected,
    Withdrawn,
    /// O usuário não conseguiu testar; não é defeito.
    Blocked,
    /// Conferência de um arquivo que saiu de "Evidências": fica no histórico e não conta.
    Removed,
}

impl ReviewMark {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "conferida",
            Self::Rejected => "recusada",
            Self::Withdrawn => "retirada",
            Self::Blocked => "bloqueada",
            Self::Removed => "removida",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [
            Self::Accepted,
            Self::Rejected,
            Self::Withdrawn,
            Self::Blocked,
            Self::Removed,
        ]
        .into_iter()
        .find(|mark| mark.as_str() == text)
    }
}

/// Uma linha do `conferencias.md`: a decisão do usuário sobre uma evidência.
#[derive(Debug, Clone)]
pub(crate) struct ReviewRecord {
    pub id: String,
    pub name: String,
    pub mark: ReviewMark,
    pub hash: String,
    pub date: String,
    pub origin: String,
    pub text: String,
    /// Célula "Marcas" (`1:ok 2:falhou`); vazia sem marcas ou em linha de antes da coluna.
    pub marks: String,
}

pub(crate) fn write_reviews(task_dir: &Path, records: &[ReviewRecord]) -> Result<()> {
    let mut text = REVIEWS_HEADER.to_string();
    for record in records {
        text.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            escape_pipes(&record.id),
            escape_pipes(&record.name),
            record.mark.as_str(),
            escape_pipes(&record.hash),
            escape_pipes(&record.date),
            escape_pipes(&record.origin),
            escape_pipes(&record.text),
            escape_pipes(&record.marks)
        ));
    }
    crate::safe_write::write(&task_dir.join(REVIEWS_FILE), text)
}

fn is_review_hash(text: &str) -> bool {
    (8..=64).contains(&text.len()) && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

fn starts_with_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 10
        && bytes[..10]
            .iter()
            .enumerate()
            .all(|(index, byte)| match index {
                4 | 7 => *byte == b'-',
                _ => byte.is_ascii_digit(),
            })
}

fn parse_review_line(line: &str) -> Option<ReviewRecord> {
    let cells = record_cells(line);
    let [id, name, mark, hash, date, origin, text, rest @ ..] = cells.as_slice() else {
        return None;
    };
    let marks = match rest {
        [] => "",
        [marks] => marks.as_str(),
        _ => return None,
    };
    if !(is_evidence_id(id) || id == REMOVED_ID)
        || !is_valid_evidence_name(name)
        || !is_review_hash(hash)
        || !starts_with_date(date)
        || !(matches!(origin.as_str(), "chat" | "painel" | "autonoma" | "oraculo")
            || origin == ReviewOrigin::Reaproveitada.as_str())
    {
        return None;
    }
    Some(ReviewRecord {
        id: id.clone(),
        name: name.clone(),
        mark: ReviewMark::parse(mark)?,
        hash: hash.clone(),
        date: date.clone(),
        origin: origin.clone(),
        text: text.clone(),
        marks: Marks::parse_cell(marks)?.cell(),
    })
}

/// Todas as linhas válidas do `conferencias.md`, na ordem; a inválida é ignorada com um aviso (CB-08).
fn parse_history(text: &str, task: &str) -> Vec<ReviewRecord> {
    let mut records: Vec<ReviewRecord> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if !line.starts_with('|') || line.starts_with("| ID |") || line.starts_with("|---") {
            continue;
        }
        let Some(record) = parse_review_line(line) else {
            eprintln!(
                "Aviso: {REVIEWS_FILE} de {task}, linha {} inválida, ignorada: {line}",
                index + 1
            );
            continue;
        };
        records.push(record);
    }
    records
}

/// Registro vigente de cada arquivo: a última linha válida dele.
pub(crate) fn parse_reviews(text: &str, task: &str) -> Vec<ReviewRecord> {
    latest(parse_history(text, task))
}

pub(crate) fn latest(history: Vec<ReviewRecord>) -> Vec<ReviewRecord> {
    let mut records: Vec<ReviewRecord> = Vec::new();
    for record in history {
        match records.iter().position(|other| other.name == record.name) {
            Some(position) => records[position] = record,
            None => records.push(record),
        }
    }
    records
}

pub(crate) fn last_of<'a>(history: &'a [ReviewRecord], name: &str) -> Option<&'a ReviewRecord> {
    history.iter().rev().find(|record| record.name == name)
}

/// Acrescenta a retirada da conferência de `name` derrubada num ajuste; `false` sem o que derrubar.
pub(crate) fn withdraw(history: &mut Vec<ReviewRecord>, name: &str, reason: &str) -> bool {
    let Some(last) = last_of(history, name) else {
        return false;
    };
    if matches!(last.mark, ReviewMark::Withdrawn | ReviewMark::Removed) {
        return false;
    }
    let record = ReviewRecord {
        mark: ReviewMark::Withdrawn,
        date: utc_now(),
        text: format!("derrubada no ajuste: {reason}"),
        marks: String::new(),
        ..last.clone()
    };
    history.push(record);
    true
}

/// Acrescenta uma linha `removida` para cada arquivo que saiu de "Evidências" e ainda tem ID.
pub(crate) fn mark_removed(history: &mut Vec<ReviewRecord>, names: &[String]) -> bool {
    let removed: Vec<ReviewRecord> = parse_names(history)
        .into_iter()
        .filter(|name| !names.contains(name))
        .filter_map(|name| last_of(history, &name))
        .filter(|last| last.id != REMOVED_ID)
        .map(|last| ReviewRecord {
            id: REMOVED_ID.to_string(),
            mark: ReviewMark::Removed,
            date: utc_now(),
            ..last.clone()
        })
        .collect();
    let changed = !removed.is_empty();
    history.extend(removed);
    changed
}

/// Arquivos do histórico, sem repetição, na ordem em que aparecem.
fn parse_names(history: &[ReviewRecord]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for record in history {
        if !names.contains(&record.name) {
            names.push(record.name.clone());
        }
    }
    names
}

/// O reaproveitamento repetido não é decisão nova.
fn repeats_reuse(history: &[ReviewRecord], record: &ReviewRecord) -> bool {
    record.origin == ReviewOrigin::Reaproveitada.as_str()
        && last_of(history, &record.name).is_some_and(|last| {
            last.mark == record.mark && last.origin == record.origin && last.hash == record.hash
        })
}

impl Tasks {
    /// Todas as decisões da tarefa; sem `conferencias.md`, as do registro antigo.
    pub(crate) fn history(&self, file: &Path, content: &str) -> Result<Vec<ReviewRecord>> {
        if is_task_folder(file) && file.join(REVIEWS_FILE).is_file() {
            let text = read(&file.join(REVIEWS_FILE))?;
            return Ok(parse_history(&text, &task_id_of(file)));
        }
        self.legacy_reviews(content)
    }

    pub(super) fn append_review(&self, file: &Path, record: ReviewRecord) -> Result<()> {
        let mut history = self.history(file, &self.review_content(file)?)?;
        if repeats_reuse(&history, &record) {
            return Ok(());
        }
        history.push(record);
        write_reviews(file, &history)
    }

    /// Conferência aceita da evidência `id` de uma tarefa, ativa ou arquivada.
    pub(crate) fn accepted_in(
        &self,
        spec: &str,
        task: &str,
        id: &str,
    ) -> Result<Option<ReviewRecord>> {
        let active = task_ref::folder_of(&self.tasks_root, spec, task);
        let folder = if active.join(REVIEWS_FILE).is_file() {
            active
        } else {
            let archive = self.harness.path("archive")?;
            archive.join(spec).join("tasks").join(task)
        };
        let Ok(text) = fs::read_to_string(folder.join(REVIEWS_FILE)) else {
            return Ok(None);
        };
        Ok(parse_reviews(&text, task)
            .into_iter()
            .find(|record| record.id == id && record.mark == ReviewMark::Accepted))
    }

    /// Versão das evidências que pedem conferência, pelos nomes e conteúdos; `None` sem nenhuma.
    pub(crate) fn evidence_version(&self, file: &Path) -> Result<Option<String>> {
        let content = self.review_content(file)?;
        let demand = Demand::of(self, file)?;
        let dir = self.evidence_dir(file)?;
        let mut shown = String::new();
        for entry in self.evidence_entries(&content)? {
            if !demand.asks(&entry) {
                continue;
            }
            let shown_hash = match self.evidence_content(&content, &dir, &entry) {
                Ok(found) if found.state == ContentState::Absent => continue,
                Ok(found) => found.hashes.current,
                // a ilegível também aparece ao usuário; decidir sobre ela é recusado à parte
                Err(_) => "ilegível".to_string(),
            };
            shown.push_str(&format!("{} {shown_hash}\n", entry.name));
        }
        Ok((!shown.is_empty()).then(|| shown_version::version_of(shown.as_bytes())))
    }

    /// ` --version <versão>` para o comando sugerido, na mesma condição em que o aceite do chat a
    /// exige; senão, vazio.
    pub(crate) fn version_hint(&self, file: &Path, spec: &str) -> Result<String> {
        if require_autonomy(&self.harness, spec, "").is_err() {
            return Ok(String::new());
        }
        let version = self.evidence_version(file)?;
        Ok(version.map_or(String::new(), |version| format!(" --version {version}")))
    }

    pub(super) fn print_evidence_version(&self, file: &Path) -> Result<()> {
        if let Some(version) = self.evidence_version(file)? {
            println!("{}", shown_version::version_line(&version));
        }
        Ok(())
    }

    /// Sob o aval, o aceite do chat só vale para a versão mostrada ao usuário.
    pub(super) fn require_shown_version(
        &self,
        file: &Path,
        spec: &str,
        task: &str,
        given: Option<&str>,
    ) -> Result<()> {
        if require_autonomy(&self.harness, spec, "").is_err() {
            return Ok(());
        }
        let Some(current) = self.evidence_version(file)? else {
            return Ok(());
        };
        if given.is_none() {
            println!("{}", shown_version::version_line(&current));
        }
        let shown_by = if self.reviewing_status(file) {
            format!("vostok task reviews {}", task_ref::joined(spec, task, " "))
        } else {
            format!("vostok task oracle list {spec}")
        };
        shown_version::require(&current, given, &shown_by)
    }
}
