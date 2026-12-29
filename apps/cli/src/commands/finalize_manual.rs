//! Casos manuais na finalização: a situação, a conferência e o HTML de cada um (SPEC-135, RF-19).

use std::path::Path;

use anyhow::Result;

use super::finalize::html_escape;
use super::finalize_media::{media_html, MediaCounts, MediaOut, Piece};
use super::manual_progress::{Listed, FOLDER};
use super::manual_record::{command, records, stage_path, CaseRecord};
use super::manual_report::sections;
use super::task::{is_task_folder, Tasks};
use crate::harness::Harness;

const EVIDENCE_LINE: &str = "Evidência:";

/// Casos de uma tarefa e o comando que os mostra.
pub(super) struct TaskCases {
    records: Vec<CaseRecord>,
    command: String,
}

impl TaskCases {
    pub(super) fn of(harness: &Harness, task: &Path) -> Result<Self> {
        let records = if is_task_folder(task) {
            records(&Tasks::new(harness.clone())?, task)?
        } else {
            Vec::new()
        };
        Ok(Self {
            records,
            command: command(task),
        })
    }

    fn find(&self, name: &str) -> Option<&CaseRecord> {
        self.records.iter().find(|record| record.view.name == name)
    }

    /// Situação da evidência em `path` na lista das fontes.
    pub(super) fn state(&self, path: &Path, name: &str) -> String {
        let Some(record) = self.find(name) else {
            let state = if path.is_file() { "existe" } else { "ausente" };
            return state.to_string();
        };
        let result = record.view.standing.result.text();
        let old = record.has_old_file.then(|| name.to_string());
        let attached = record.attachments();
        let attached = attached.map(|file| stage_path(&file.attachment));
        let files: Vec<String> = old.into_iter().chain(attached).collect();
        if files.is_empty() {
            return format!("{result}; sem anexo");
        }
        format!("{result}; anexos: {}", files.join(", "))
    }

    /// O que impede a evidência de entrar no documento; `shown` é o caminho como aparece na mensagem.
    pub(super) fn problem(&self, path: &Path, shown: &str, name: &str) -> Option<String> {
        let Some(record) = self.find(name) else {
            return (!path.is_file()).then(|| format!("evidência ausente: {shown}"));
        };
        if let Some(error) = record.unreadable() {
            return Some(format!("caso manual ilegível: {name}: {error}"));
        }
        let problem = record.problem()?;
        Some(format!("{problem}: {name}; veja {}", self.command))
    }

    /// HTML da evidência: o caso, com os anexos e as rodadas, ou só o arquivo quando não há caso.
    pub(super) fn html(&self, out: &mut MediaOut, piece: &Piece) -> Result<Vec<u8>> {
        let Some(record) = self.find(piece.name) else {
            return media_html(out, piece);
        };
        let mut counts = MediaCounts::default();
        let mut inner = MediaOut {
            config: out.config.clone(),
            stage: out.stage,
            counts: &mut counts,
            errors: out.errors,
        };
        let html = case_html(record, &mut inner, piece)?;
        // o total é de evidências, não de arquivos
        if counts.assets > 0 {
            out.counts.assets += 1;
        } else {
            out.counts.embedded += 1;
        }
        Ok(html)
    }
}

fn case_html(record: &CaseRecord, out: &mut MediaOut, piece: &Piece) -> Result<Vec<u8>> {
    let mut html: Vec<u8> = Vec::new();
    for lines in sections(&record.view).iter().skip(1) {
        let shown = lines.iter().filter(|line| !line.starts_with(EVIDENCE_LINE));
        html.extend(paragraph(shown));
    }
    if record.has_old_file {
        html.extend(media_html(out, piece)?);
    }
    for listed in record.attachments() {
        html.extend(attachment_html(listed, out, piece)?);
    }
    if !record.has_old_file && record.attachments().next().is_none() {
        html.extend_from_slice(b"<p class=\"na\">Sem anexo.</p>");
    }
    html.extend(paragraph(record.round_lines().iter()));
    Ok(html)
}

/// Um `<p>` com uma linha por item. O texto é do usuário: vai escapado e nunca vira formatação.
fn paragraph<'l>(lines: impl Iterator<Item = &'l String>) -> Vec<u8> {
    let lines: Vec<String> = lines.map(|line| html_escape(line)).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    format!("<p>{}</p>", lines.join("<br>")).into_bytes()
}

fn attachment_html(listed: &Listed, out: &mut MediaOut, piece: &Piece) -> Result<Vec<u8>> {
    let attachment = &listed.attachment;
    let label = format!(
        "{} ({})",
        stage_path(attachment),
        attachment.origin.as_str()
    );
    let mut html = format!("<p class=\"piece-label\">{}</p>", html_escape(&label)).into_bytes();
    if !listed.path.is_file() {
        html.extend_from_slice(b"<p class=\"na\">arquivo ausente</p>");
        return Ok(html);
    }
    let stage = attachment.stage.folder();
    let folder = format!("{}/{FOLDER}/{}/{stage}", piece.folder, piece.name);
    let file = Piece {
        source: &listed.path,
        folder: &folder,
        name: &attachment.file,
    };
    html.extend(media_html(out, &file)?);
    Ok(html)
}
