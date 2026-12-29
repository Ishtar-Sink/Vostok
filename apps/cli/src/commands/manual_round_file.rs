//! `rodadas/N/resultado.yml`: o teste anterior de um caso manual, com o resultado, as notas e os anexos
//! dele (SPEC-135, RF-16).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::Value;

use super::evidence_marks::Marks;
use super::manual_progress::{
    attachments_value, before_value, map_of, marks_of, notes_value, object, parse_attachments,
    parse_before, parse_notes, text_of, unreadable, Attachment, Before, Case, Listed, Progress,
    Stage,
};
use super::question::yaml;
use super::review_file::ReviewRecord;
use super::review_hash::{file_hash, GONE};
use crate::safe_write;

pub(super) const FOLDER: &str = "rodadas";
const RESULT_FILE: &str = "resultado.yml";
/// Número do arquivo do caminho antigo na rodada: os anexos começam em `01-`.
const LEGACY_PREFIX: &str = "00-";

/// Teste anterior do caso, como o usuário o decidiu.
#[derive(Debug)]
// A leitura inteira é dos documentos finais (TASK-09) e da tela (TASK-08).
#[allow(dead_code)]
pub(crate) struct Round {
    pub number: u32,
    pub result: String,
    pub text: String,
    pub marks: Marks,
    pub notes: BTreeMap<String, String>,
    pub before: Before,
    pub attachments: Vec<Listed>,
    pub date: String,
    pub origin: String,
    pub hash: String,
}

impl Round {
    pub(super) fn is_of(&self, decision: &ReviewRecord) -> bool {
        self.date == decision.date
            && self.hash == decision.hash
            && self.text == decision.text
            && self.marks.cell() == decision.marks
    }

    pub(super) fn holds(&self, attachment: &Attachment) -> bool {
        let same = |listed: &Listed| listed.attachment.file == attachment.file;
        attachment.stage == Stage::After && self.attachments.iter().any(same)
    }
}

fn round_folder(case: &Case, number: u32) -> PathBuf {
    case.folder().join(FOLDER).join(number.to_string())
}

pub(super) fn kept_path(case: &Case, number: u32, file: &str) -> PathBuf {
    let folder = round_folder(case, number).join(Stage::After.folder());
    folder.join(file)
}

/// Lugar de antes da rodada em que o anexo ainda está, com o mesmo conteúdo.
fn left_behind(case: &Case, attachment: &Attachment) -> Result<Option<PathBuf>> {
    let mut places = vec![case.stage_folder(Stage::After).join(&attachment.file)];
    if attachment.file == format!("{LEGACY_PREFIX}{}", case.name()) {
        places.push(case.legacy_path());
    }
    for path in places {
        if path.is_file() && file_hash(&path)? == attachment.sha256 {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// Rodadas guardadas, da mais antiga para a mais nova. O anexo ainda não movido aparece onde está.
pub(crate) fn rounds(case: &Case) -> Result<Vec<Round>> {
    let folder = case.folder().join(FOLDER);
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("não foi possível ler {}", folder.display()))
        }
    };
    let mut numbers = Vec::new();
    for entry in entries {
        let entry = entry?;
        let number = entry.file_name().to_string_lossy().parse::<u32>();
        if let Ok(number) = number {
            if entry.path().join(RESULT_FILE).is_file() {
                numbers.push(number);
            }
        }
    }
    numbers.sort_unstable();
    let read = |number| read_round(case, number);
    numbers.into_iter().map(read).collect()
}

fn read_round(case: &Case, number: u32) -> Result<Round> {
    let path = round_folder(case, number).join(RESULT_FILE);
    fs::read_to_string(&path)
        .map_err(anyhow::Error::from)
        .and_then(|text| parse_round(case, number, &yaml::parse(&text)?))
        .map_err(|error| unreadable(&path, &error))
}

fn parse_round(case: &Case, number: u32, value: &Value) -> Result<Round> {
    let map = map_of(Some(value), RESULT_FILE)?;
    let mut attachments = Vec::new();
    for attachment in parse_attachments(&map)? {
        let kept = kept_path(case, number, &attachment.file);
        let path = if kept.is_file() {
            kept
        } else {
            left_behind(case, &attachment)?.unwrap_or(kept)
        };
        attachments.push(Listed {
            attachment,
            path,
            legacy: false,
        });
    }
    Ok(Round {
        number,
        result: text_of(&map, "result")?,
        text: text_of(&map, "text")?,
        marks: marks_of(&map)?,
        notes: parse_notes(&map)?,
        before: parse_before(&map)?,
        attachments,
        date: text_of(&map, "date")?,
        origin: text_of(&map, "origin")?,
        hash: text_of(&map, "hash")?,
    })
}

/// Decisão que sai do caso e o que ela julgou.
pub(super) struct Decided {
    pub record: ReviewRecord,
    /// O arquivo do caminho antigo é o que o usuário viu; se foi trocado depois, não é da rodada.
    pub is_current: bool,
    /// O roteiro ainda é o que a decisão julgou.
    pub same_script: bool,
}

/// Anexos de depois da rodada nova, com o SHA-256 do que está no disco.
fn round_attachments(
    case: &Case,
    progress: &Progress,
    decided: &Decided,
) -> Result<Vec<Attachment>> {
    let mut kept = Vec::new();
    for Listed {
        mut attachment,
        path,
        legacy,
    } in case.attachments(progress)
    {
        if attachment.stage != Stage::After || (legacy && !decided.is_current) {
            continue;
        }
        if legacy {
            attachment.file = format!("{LEGACY_PREFIX}{}", attachment.file);
        }
        let hash = file_hash(&path)?;
        if hash != GONE {
            attachment.sha256 = hash;
        }
        kept.push(attachment);
    }
    Ok(kept)
}

/// Grava a rodada e a devolve como ficou no disco.
pub(super) fn write_round(
    case: &Case,
    number: u32,
    progress: &Progress,
    decided: &Decided,
) -> Result<Round> {
    let record = &decided.record;
    let attachments = round_attachments(case, progress, decided)?;
    let folder = round_folder(case, number);
    fs::create_dir_all(&folder)
        .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    let value = object([
        ("result", record.mark.as_str().into()),
        ("text", record.text.as_str().into()),
        ("marks", record.marks.as_str().into()),
        ("notes", notes_value(&progress.notes)),
        ("before", before_value(&progress.before)),
        ("attachments", attachments_value(&attachments)),
        ("date", record.date.as_str().into()),
        ("origin", record.origin.as_str().into()),
        ("hash", record.hash.as_str().into()),
    ]);
    safe_write::write(&folder.join(RESULT_FILE), yaml::emit(&value))?;
    read_round(case, number)
}
