//! Formato do conferencias.md da tarefa em pasta: uma linha por evidência conferida, recusada ou retirada (SPEC-105, RF-39, RNF-04).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::evidence_marks::Marks;
use super::task::{
    escape_pipes, is_evidence_id, is_valid_evidence_name, record_cells, write, ReviewOrigin,
    REMOVED_ID, REVIEWS_FILE,
};

const REVIEWS_HEADER: &str =
    "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewMark {
    Accepted,
    Rejected,
    Withdrawn,
    /// Conferência de um arquivo que saiu de "Evidências": fica no histórico e não conta.
    Removed,
}

impl ReviewMark {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "conferida",
            Self::Rejected => "recusada",
            Self::Withdrawn => "retirada",
            Self::Removed => "removida",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [
            Self::Accepted,
            Self::Rejected,
            Self::Withdrawn,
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
    let temporary = task_dir.join(format!("{REVIEWS_FILE}.tmp"));
    write(&temporary, &text)?;
    fs::rename(&temporary, task_dir.join(REVIEWS_FILE))
        .with_context(|| format!("não foi possível gravar {REVIEWS_FILE}"))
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
        || !(matches!(origin.as_str(), "chat" | "painel" | "autonoma")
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

/// Registros do `conferencias.md`; a linha inválida é ignorada com um aviso (CB-08) e, para o mesmo
/// arquivo, vale a última linha válida.
pub(crate) fn parse_reviews(text: &str, task: &str) -> Vec<ReviewRecord> {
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
        match records.iter().position(|other| other.name == record.name) {
            Some(position) => records[position] = record,
            None => records.push(record),
        }
    }
    records
}
