//! Casos de teste manual de uma tarefa: o resultado de cada um, a contagem e o roteiro com o andamento
//! (SPEC-135, RF-13, RF-17).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::evidence_fields::{evidence_lines, opening_text, FAILS_IF_FIELD, OBJECTIVE_FIELD};
use super::evidence_marks::{Mark, MarkItem, MarkList, Marks};
use super::manual_case::{self, Edges, ManualCase};
use super::manual_progress::{Before, Listed, Progress};
use super::oracle::standing::Demand;
use super::oracle::watch_list::title_of;
use super::review_file::{ReviewMark, ReviewRecord};
use super::review_hash::{ContentState, ReviewHashes};
use super::task::{evidence_id, is_valid_evidence_name, EvidenceEntry, Tasks};

const UNMARKED: &str = "sem marca";
const BEFORE_TOO_LATE: &str =
    "Antes (a tarefa já começou sem este resultado; falta o motivo de não haver o antes):";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaseResult {
    Passed,
    Failed,
    Blocked,
    Missing,
    /// Evidência manual sem roteiro, em que o arquivo basta.
    NotAsked,
}

impl CaseResult {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Passed => "passou",
            Self::Failed => "falhou",
            Self::Blocked => "bloqueado",
            Self::Missing => "falta testar",
            Self::NotAsked => "vale o arquivo anexado; a conferência não foi pedida",
        }
    }
}

/// Onde o caso está: a decisão que vale agora ou o andamento salvo.
pub(crate) struct Standing {
    pub(crate) result: CaseResult,
    /// Texto da conferência que vale.
    pub(crate) reason: String,
    /// Data da decisão que vale; vazia sem decisão.
    pub(crate) decided_at: String,
    pub(crate) marks: Marks,
    pub(crate) progress: Progress,
    pub(crate) attachments: Vec<Listed>,
    pub(crate) notice: Option<String>,
    /// O andamento não pôde ser lido; `notice` traz o erro.
    pub(crate) unreadable: bool,
}

impl Standing {
    fn unknown(notice: String) -> Self {
        Self {
            result: CaseResult::Missing,
            reason: String::new(),
            decided_at: String::new(),
            marks: Marks::default(),
            progress: Progress::default(),
            attachments: Vec::new(),
            notice: Some(notice),
            unreadable: true,
        }
    }

    fn mark_of(&self, item: MarkItem) -> Option<Mark> {
        let before = &self.progress.before.marks;
        self.marks.mark_of(item).or_else(|| before.mark_of(item))
    }
}

/// Caso como a impressão mostra.
pub(crate) struct CaseView {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) title: String,
    request: String,
    objective: String,
    pub(crate) fails_if: String,
    pub(crate) has_script: bool,
    pub(crate) script: ManualCase,
    pub(crate) standing: Standing,
    /// A tarefa já começou: não dá mais para testar o antes.
    started: bool,
}

impl CaseView {
    /// Falta o resultado de antes, sem motivo para ele não existir; no ilegível, não dá para saber.
    pub(crate) fn asks_before(&self) -> bool {
        let before = &self.standing.progress.before;
        self.standing.result == CaseResult::Missing && before.is_pending(self.script.before.len())
    }

    pub(crate) fn unreadable(&self) -> Option<&str> {
        let notice = self.standing.notice.as_deref();
        notice.filter(|_| self.standing.unreadable)
    }

    pub(crate) fn notice(&self) -> Option<&str> {
        let notice = self.standing.notice.as_deref();
        notice.filter(|_| !self.standing.unreadable)
    }
}

/// Quantos casos da tarefa estão em cada resultado.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    pub passed: usize,
    pub failed: usize,
    pub blocked: usize,
    pub missing: usize,
}

impl Tally {
    pub(crate) fn line(&self) -> String {
        format!(
            "Casos: {}, {}, {}, {}",
            counted(self.passed, "passou", "passaram"),
            counted(self.failed, "falhou", "falharam"),
            counted(self.blocked, "bloqueado", "bloqueados"),
            counted(self.missing, "falta", "faltam"),
        )
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Aceite, recusa ou bloqueio de `name` que vale para o conteúdo atual.
pub(crate) fn decision_of<'r>(
    reviews: &'r [ReviewRecord],
    name: &str,
    hashes: &ReviewHashes,
) -> Option<&'r ReviewRecord> {
    reviews.iter().find(|record| {
        record.name == name
            && !matches!(record.mark, ReviewMark::Withdrawn | ReviewMark::Removed)
            && hashes.matches(&record.hash)
    })
}

/// O que é lido uma vez só para todos os casos da tarefa.
struct Scene<'t> {
    tasks: &'t Tasks,
    content: String,
    /// Só a lista de "Evidências", de onde sai o roteiro.
    section: String,
    dir: PathBuf,
    reviews: Vec<ReviewRecord>,
    demand: Demand,
    started: bool,
}

/// Casos de teste manual da tarefa, na ordem de "Evidências".
pub(crate) fn cases(tasks: &Tasks, file: &Path) -> Result<Vec<CaseView>> {
    let content = tasks.review_content(file)?;
    let scene = Scene {
        dir: tasks.evidence_dir(file)?,
        reviews: tasks.reviews(file, &content)?,
        demand: Demand::of(tasks, file)?,
        started: tasks.rehearsal_started(file)?,
        section: tasks.subsection(&content, "evidence_subsection")?,
        tasks,
        content,
    };
    let manual = tasks.evidence_kinds().manual;
    Ok(tasks
        .evidence_entries(&scene.content)?
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.kind == manual)
        .map(|(index, entry)| view_of(&scene, evidence_id(index), entry))
        .collect())
}

fn view_of(scene: &Scene, id: String, entry: &EvidenceEntry) -> CaseView {
    let lines = evidence_lines(&scene.section, &entry.name);
    let text_of = |field: &str| {
        let text = lines.iter().find_map(|line| opening_text(line, field));
        text.unwrap_or_default().to_string()
    };
    let has_script = manual_case::has_script(&lines);
    CaseView {
        id,
        name: entry.name.clone(),
        title: title_of(entry),
        request: entry.rest.clone(),
        objective: text_of(OBJECTIVE_FIELD),
        fails_if: text_of(FAILS_IF_FIELD),
        has_script,
        script: manual_case::read(&lines),
        // um caso ilegível não pode esconder os outros
        standing: standing_of(scene, entry, has_script)
            .unwrap_or_else(|error| Standing::unknown(format!("{error:#}"))),
        started: scene.started,
    }
}

fn standing_of(scene: &Scene, entry: &EvidenceEntry, has_script: bool) -> Result<Standing> {
    let name = &entry.name;
    if !is_valid_evidence_name(name) {
        bail!("nome de evidência inválido: '{name}'");
    }
    let (tasks, content, dir) = (scene.tasks, &scene.content, &scene.dir);
    let found = tasks.evidence_content(content, dir, entry)?;
    let case = tasks.manual_case(content, dir, name)?;
    let loaded = case.load()?;
    let decision = decision_of(&scene.reviews, name, &found.hashes);
    let file_is_enough =
        !has_script && found.state == ContentState::Ready && !scene.demand.asks(entry);
    let result = match decision {
        Some(record) => record.mark.into(),
        None if file_is_enough => CaseResult::NotAsked,
        None => CaseResult::Missing,
    };
    let marks = match decision {
        Some(record) => Marks::parse_cell(&record.marks).unwrap_or_default(),
        None => loaded.progress.marks.clone(),
    };
    let (reason, decided_at) = decision
        .map(|record| (record.text.clone(), record.date.clone()))
        .unwrap_or_default();
    Ok(Standing {
        result,
        reason,
        decided_at,
        marks,
        attachments: case.attachments(&loaded.progress),
        progress: loaded.progress,
        notice: loaded.discarded.map(str::to_string),
        unreadable: false,
    })
}

pub(crate) fn tally(cases: &[CaseView]) -> Tally {
    let mut tally = Tally::default();
    for case in cases {
        match case.standing.result {
            CaseResult::Passed => tally.passed += 1,
            CaseResult::Failed => tally.failed += 1,
            CaseResult::Blocked => tally.blocked += 1,
            CaseResult::Missing => tally.missing += 1,
            CaseResult::NotAsked => {}
        }
    }
    tally
}

/// Roteiro dos casos com o andamento; com `only`, só o do ID dado.
pub(crate) fn text(cases: &[CaseView], only: Option<&str>) -> String {
    let blocks: Vec<String> = cases
        .iter()
        .filter(|case| only.is_none_or(|id| case.id == id))
        .map(case_text)
        .collect();
    blocks.join("\n\n")
}

fn case_text(case: &CaseView) -> String {
    let mut parts = sections(case);
    let attachments = listed("Anexos:", attachment_lines(&case.standing));
    if !attachments.is_empty() {
        parts.push(attachments);
    }
    let texts: Vec<String> = parts.iter().map(|lines| lines.join("\n")).collect();
    texts.join("\n\n")
}

/// Partes do caso, sem os anexos: a primeira é o título, e a segunda começa por `Evidência:`.
pub(crate) fn sections(case: &CaseView) -> Vec<Vec<String>> {
    let script = &case.script;
    let parts = [
        vec![format!("#### {}: {}", case.id, case.title)],
        header(case),
        listed("Preparar:", numbered(&script.prepare)),
        listed("Passos:", numbered(&script.steps)),
        before_section(case),
        listed(
            "Deve acontecer:",
            marked(case, MarkList::Must, &script.must),
        ),
        sentence("Falha se", &case.fails_if),
        edges_section(case),
    ];
    let filled = parts.into_iter().filter(|lines| !lines.is_empty());
    filled.collect()
}

fn header(case: &CaseView) -> Vec<String> {
    let standing = &case.standing;
    let mut result = format!("Resultado: {}", standing.result.text());
    if !standing.reason.is_empty() {
        result.push_str(&format!(": {}", standing.reason));
    }
    let mut lines = vec![
        format!("Evidência: {} (`{}`)", case.request, case.name),
        result,
    ];
    if standing.result == CaseResult::Missing {
        lines.extend(sentence("Novo teste", &standing.progress.retest_reason));
    }
    lines.extend(sentence("Objetivo", &case.objective));
    lines.extend(sentence(
        "Aviso",
        standing.notice.as_deref().unwrap_or_default(),
    ));
    lines
}

fn sentence(label: &str, text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![format!("{label}: {text}")]
}

fn listed(title: &str, items: Vec<String>) -> Vec<String> {
    if items.is_empty() {
        return items;
    }
    std::iter::once(title.to_string()).chain(items).collect()
}

fn numbered(items: &[String]) -> Vec<String> {
    let numbers = 1..;
    numbers
        .zip(items)
        .map(|(number, text)| format!("{number}. {text}"))
        .collect()
}

fn before_section(case: &CaseView) -> Vec<String> {
    let (items, standing) = (&case.script.before, &case.standing);
    let before: &Before = &standing.progress.before;
    if items.is_empty() {
        return Vec::new();
    }
    if !before.missing_reason.is_empty() {
        let reason = format!("sem comparação possível: {}", before.missing_reason);
        return sentence("Antes", &reason);
    }
    let title = match (case.asks_before(), case.started) {
        (true, true) => BEFORE_TOO_LATE,
        (true, false) => "Antes (falta registrar):",
        (false, _) => "Antes:",
    };
    listed(title, marked(case, MarkList::Before, items))
}

fn edges_section(case: &CaseView) -> Vec<String> {
    match &case.script.edges {
        Edges::Absent => Vec::new(),
        Edges::Sentence(text) => sentence("Casos de borda", text),
        Edges::Items(items) => listed("Casos de borda:", marked(case, MarkList::Edges, items)),
    }
}

fn marked(case: &CaseView, list: MarkList, items: &[String]) -> Vec<String> {
    let line = |(number, text): (usize, &String)| {
        let item = MarkItem { list, number };
        let mark = case.standing.mark_of(item).map_or(UNMARKED, Mark::as_str);
        let note = case.standing.progress.notes.get(&item.to_string());
        let note = note.map(|note| format!(" Nota: {note}"));
        format!("{item}. {text} [{mark}]{}", note.unwrap_or_default())
    };
    (1..).zip(items).map(line).collect()
}

fn attachment_lines(standing: &Standing) -> Vec<String> {
    let line = |listed: &Listed| {
        let found = &listed.attachment;
        let gone = if listed.path.is_file() {
            ""
        } else {
            " (arquivo ausente)"
        };
        if listed.legacy {
            return format!("- {}{gone}", found.file);
        }
        let (folder, origin) = (found.stage.folder(), found.origin.as_str());
        format!("- {folder}/{} ({origin}){gone}", found.file)
    };
    standing.attachments.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ct16_count_line_follows_the_contract() {
        let line = |passed, failed, blocked, missing| {
            let tally = Tally {
                passed,
                failed,
                blocked,
                missing,
            };
            tally.line()
        };
        assert_eq!(
            line(12, 1, 1, 13),
            "Casos: 12 passaram, 1 falhou, 1 bloqueado, 13 faltam"
        );
        assert_eq!(
            line(1, 2, 0, 1),
            "Casos: 1 passou, 2 falharam, 0 bloqueados, 1 falta"
        );
    }
}
