//! O que cada evidência ainda espera do usuário (conferir, testar ou desbloquear) e os textos que o
//! mostram (SPEC-135, RF-14).

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::manual_report::decision_of;
use super::oracle::standing::Demand;
use super::quick::task_ref::joined;
use super::review_file::{ReviewMark, ReviewRecord};
use super::review_hash::{ContentState, EvidenceContent};
use super::task::{
    evidence_id, evidence_line, is_task_folder, is_valid_evidence_name, layout, EvidenceEntry,
    ReviewState, TaskDoc, Tasks,
};

pub(crate) const TO_REVIEW: &str = "a conferir";
pub(crate) const TO_TEST: &str = "falta testar";
pub(crate) const BLOCKED: &str = "bloqueada";
pub(crate) const MISSING: &str = "não gerada";
const REVIEWED: &str = "conferida";
const REJECTED: &str = "recusada";
const NOT_ASKED: &str = "sem aval";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Waits {
    Review,
    Test,
    /// Traz o motivo do bloqueio.
    Blocked(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub id: String,
    pub name: String,
    pub waits: Waits,
}

impl Waiting {
    /// O que falta na evidência do estado dado; `None` quando nada é esperado do usuário.
    pub(crate) fn of_state(index: usize, state: &ReviewState) -> Option<Self> {
        let waits = match state.status {
            TO_REVIEW => Waits::Review,
            TO_TEST => Waits::Test,
            BLOCKED => Waits::Blocked(state.reason.clone()),
            _ => return None,
        };
        Some(Self {
            id: evidence_id(index),
            name: state.name.clone(),
            waits,
        })
    }

    pub(crate) fn label(&self) -> String {
        match &self.waits {
            Waits::Review => self.id.clone(),
            Waits::Test => format!("{} ({TO_TEST})", self.id),
            Waits::Blocked(reason) => format!("{} ({BLOCKED}: {reason})", self.id),
        }
    }

    pub(crate) fn named_label(&self) -> String {
        format!("{} {}", self.label(), self.name)
    }
}

/// Tarefa cujas pendências são mostradas.
pub(crate) struct Place<'a> {
    pub tasks: &'a Tasks,
    pub file: &'a Path,
    pub spec: &'a str,
    pub task: &'a str,
}

/// O que é lido uma vez só para todas as evidências da tarefa.
struct Scene<'t> {
    tasks: &'t Tasks,
    content: String,
    dir: PathBuf,
    entries: Vec<EvidenceEntry>,
    reviews: Vec<ReviewRecord>,
    demand: Demand,
    manual: String,
}

impl<'t> Scene<'t> {
    fn read(tasks: &'t Tasks, file: &Path) -> Result<Self> {
        let content = tasks.review_content(file)?;
        Ok(Self {
            dir: tasks.evidence_dir(file)?,
            entries: tasks.evidence_entries(&content)?,
            reviews: tasks.reviews(file, &content)?,
            demand: Demand::of(tasks, file)?,
            manual: tasks.manual_kind(),
            tasks,
            content,
        })
    }

    fn found(&self, entry: &EvidenceEntry) -> Result<EvidenceContent> {
        self.tasks.evidence_content(&self.content, &self.dir, entry)
    }

    fn decision(&self, entry: &EvidenceEntry, found: &EvidenceContent) -> Option<&ReviewRecord> {
        decision_of(&self.reviews, &entry.name, &found.hashes)
    }

    /// Com roteiro, o anexo não prova o resultado; sem roteiro, o arquivo basta.
    fn has_script(&self, entry: &EvidenceEntry) -> Result<bool> {
        if !is_valid_evidence_name(&entry.name) {
            return Ok(false);
        }
        let case = self
            .tasks
            .manual_case(&self.content, &self.dir, &entry.name)?;
        Ok(case.has_script())
    }

    fn waits(&self, entry: &EvidenceEntry, found: &EvidenceContent) -> Result<Option<Waits>> {
        let is_manual = entry.kind == self.manual;
        match self.decision(entry, found).filter(|_| is_manual) {
            Some(record) if record.mark == ReviewMark::Blocked => {
                return Ok(Some(Waits::Blocked(record.text.clone())));
            }
            Some(record) => {
                return Ok((record.mark == ReviewMark::Rejected).then_some(Waits::Review));
            }
            None if is_manual
                && (found.state != ContentState::Ready || self.has_script(entry)?) =>
            {
                return Ok(Some(Waits::Test));
            }
            None => {}
        }
        let unreviewed = self.demand.asks(entry) && found.unreviewed(&self.reviews, &entry.name);
        Ok(unreviewed.then_some(Waits::Review))
    }

    fn state(&self, entry: &EvidenceEntry) -> Result<ReviewState> {
        let found = self.found(entry)?;
        let waits = self.waits(entry, &found)?;
        let decision = self.decision(entry, &found);
        let is_manual = entry.kind == self.manual;
        let status = match (&waits, decision.map(|record| record.mark)) {
            (Some(Waits::Blocked(_)), _) => BLOCKED,
            (Some(Waits::Test), _) => TO_TEST,
            _ if !self.demand.asks(entry) && !(is_manual && decision.is_some()) => NOT_ASKED,
            (_, Some(ReviewMark::Accepted)) => REVIEWED,
            (_, Some(ReviewMark::Rejected)) => REJECTED,
            _ if found.state == ContentState::Absent => MISSING,
            _ => TO_REVIEW,
        };
        let text = |read: fn(&ReviewRecord) -> &String| {
            let decided = decision.filter(|_| [REVIEWED, REJECTED, BLOCKED].contains(&status));
            decided.map(read).cloned().unwrap_or_default()
        };
        let without_file = found.state == ContentState::Absent && decision.is_none();
        Ok(ReviewState {
            name: entry.name.clone(),
            kind: entry.kind.clone(),
            status,
            reason: text(|record| &record.text),
            reviewed_at: text(|record| &record.date),
            origin: text(|record| &record.origin),
            sha256: if without_file {
                String::new()
            } else {
                found.hashes.short().to_string()
            },
        })
    }

    /// Estado da evidência que não pôde ser lida: o erro de uma não pode esconder as outras.
    fn unreadable(&self, entry: &EvidenceEntry, error: &anyhow::Error) -> ReviewState {
        let is_shown = self.demand.asks(entry) || entry.kind == self.manual;
        ReviewState {
            name: entry.name.clone(),
            kind: entry.kind.clone(),
            status: if is_shown { TO_REVIEW } else { NOT_ASKED },
            reason: if is_shown {
                format!("{error:#}")
            } else {
                String::new()
            },
            reviewed_at: String::new(),
            origin: String::new(),
            sha256: String::new(),
        }
    }
}

/// O que ainda depende do usuário, na ordem das evidências.
pub(crate) fn list(tasks: &Tasks, file: &Path) -> Result<Vec<Waiting>> {
    let scene = Scene::read(tasks, file)?;
    let mut waiting = Vec::new();
    for (index, entry) in scene.entries.iter().enumerate() {
        if let Some(waits) = scene.waits(entry, &scene.found(entry)?)? {
            waiting.push(Waiting {
                id: evidence_id(index),
                name: entry.name.clone(),
                waits,
            });
        }
    }
    Ok(waiting)
}

/// Só o que o agente nunca decide: caso por testar, bloqueado ou manual com andamento a conferir. Sem
/// evidência manual ou sem o arquivo da verificação, nenhum arquivo do teste manual é lido.
pub(crate) fn only_user(tasks: &Tasks, file: &Path) -> Result<Vec<Waiting>> {
    if is_task_folder(file) && !file.join(&layout().verification).is_file() {
        return Ok(Vec::new());
    }
    let manual = tasks.manual_kind();
    let entries = tasks.evidence_entries(&tasks.review_content(file)?)?;
    if entries.iter().all(|entry| entry.kind != manual) {
        return Ok(Vec::new());
    }
    let scene = Scene::read(tasks, file)?;
    let mut waiting = Vec::new();
    for (index, entry) in scene.entries.iter().enumerate() {
        if entry.kind != manual {
            continue;
        }
        let found = scene.found(entry)?;
        let by_agent = !found.by_case || scene.decision(entry, &found).is_some();
        match scene.waits(entry, &found)? {
            None => {}
            Some(Waits::Review) if by_agent => {}
            Some(waits) => waiting.push(Waiting {
                id: evidence_id(index),
                name: entry.name.clone(),
                waits,
            }),
        }
    }
    Ok(waiting)
}

/// Estado de conferência de cada evidência da tarefa, em pasta ou em arquivo único.
pub(crate) fn states(tasks: &Tasks, file: &Path) -> Result<Vec<ReviewState>> {
    let scene = Scene::read(tasks, file)?;
    let state = |entry| {
        let read = scene.state(entry);
        read.unwrap_or_else(|error| scene.unreadable(entry, &error))
    };
    Ok(scene.entries.iter().map(state).collect())
}

/// Casos por testar e bloqueados num texto só; `item` escreve cada bloqueado.
fn grouped(waiting: &[Waiting], colon: &str, item: impl Fn(&str, &str) -> String) -> String {
    let (mut to_test, mut blocked) = (Vec::new(), Vec::new());
    for case in waiting {
        match &case.waits {
            Waits::Review => {}
            Waits::Test => to_test.push(case.id.clone()),
            Waits::Blocked(reason) => blocked.push(item(&case.id, reason)),
        }
    }
    let parts: Vec<String> = [(TO_TEST, to_test), (BLOCKED, blocked)]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(title, items)| format!("{title}{colon} {}", items.join(", ")))
        .collect();
    parts.join("; ")
}

/// `falta testar EV-02; bloqueada EV-03`; vazio sem caso nesses estados.
pub(crate) fn stop_text(waiting: &[Waiting]) -> String {
    grouped(waiting, "", |id, _| id.to_string())
}

/// `falta testar: EV-02; bloqueada: EV-03 (sem o aparelho)`; vazio sem caso nesses estados.
pub(crate) fn plan_text(waiting: &[Waiting]) -> String {
    grouped(waiting, ":", |id, reason| format!("{id} ({reason})"))
}

/// Motivo gravado no registro enquanto o resultado das evidências espera o usuário.
pub(crate) fn pending_detail(waiting: &[Waiting]) -> &'static str {
    if waiting.iter().any(|case| case.waits == Waits::Review) {
        "evidência sem conferência humana"
    } else {
        "caso de teste manual sem resultado"
    }
}

/// Uma linha por evidência que espera `wanted`.
fn lines_of(place: &Place, waiting: &[Waiting], wanted: fn(&Waits) -> bool) -> Result<Vec<String>> {
    let content = place.tasks.review_content(place.file)?;
    let dir = place.tasks.evidence_dir(place.file)?;
    let entries = place.tasks.evidence_entries(&content)?;
    let mut lines = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let id = evidence_id(index);
        let Some(case) = waiting.iter().find(|case| case.id == id) else {
            continue;
        };
        if !wanted(&case.waits) {
            continue;
        }
        let description = match &case.waits {
            Waits::Review => "",
            Waits::Test => entry.rest.as_str(),
            Waits::Blocked(reason) => reason.as_str(),
        };
        let path = dir.join(&entry.name);
        lines.push(evidence_line(index, &entry.name, &path, description));
    }
    Ok(lines)
}

/// As evidências a conferir, abaixo de `heading`; vazio sem nenhuma.
fn review_lines(place: &Place, waiting: &[Waiting], heading: &str) -> Result<Vec<String>> {
    let lines = lines_of(place, waiting, |waits| *waits == Waits::Review)?;
    Ok(titled(heading.to_string(), lines))
}

/// O pedido de teste e os casos bloqueados.
fn case_lines(place: &Place, waiting: &[Waiting]) -> Result<Vec<String>> {
    let ids = joined(place.spec, place.task, " ");
    let to_test = lines_of(place, waiting, |waits| *waits == Waits::Test)?;
    let blocked = lines_of(place, waiting, |waits| matches!(waits, Waits::Blocked(_)))?;
    let asked = format!(
        "Casos de teste manual sem resultado (peça o teste ao usuário: vostok task manual {ids}):"
    );
    let stopped = "Casos de teste manual bloqueados (esperam o usuário):".to_string();
    Ok([titled(asked, to_test), titled(stopped, blocked)].concat())
}

fn titled(title: String, lines: Vec<String>) -> Vec<String> {
    if lines.is_empty() {
        return lines;
    }
    std::iter::once(title).chain(lines).collect()
}

pub(crate) fn unreviewed_heading(place: &Place) -> Result<String> {
    let hint = place.tasks.version_hint(place.file, place.spec)?;
    Ok(format!(
        "Evidências sem conferência humana; mostre cada uma ao usuário e, com a resposta dele, execute vostok task evidence {} {} --reviewed <EV-NN|arquivo>{hint}:",
        place.spec, place.task
    ))
}

/// Mostra tudo o que espera o usuário e a versão das evidências que ele vai ver.
pub(crate) fn print(place: &Place, waiting: &[Waiting], heading: &str) -> Result<()> {
    if waiting.is_empty() {
        return Ok(());
    }
    for line in review_lines(place, waiting, heading)? {
        println!("{line}");
    }
    place.tasks.print_evidence_version(place.file)?;
    for line in case_lines(place, waiting)? {
        println!("{line}");
    }
    Ok(())
}

/// Depois de gravar conferências, recalcula o resultado sem gerar nem apagar evidências: só muda
/// `evidence_result` quando ele está `pending`, que é o estado da finalização. Devolve as linhas que
/// o comando mostra.
pub(crate) fn review_outcome(place: &Place) -> Result<Vec<String>> {
    let (tasks, file) = (place.tasks, place.file);
    let waiting = list(tasks, file)?;
    let pending = TaskDoc::at(file).get("evidence_result")? == "pending";
    if pending && waiting.is_empty() {
        TaskDoc::at(file).set("evidence_result", "passed")?;
        let total = tasks.evidence_entries(&tasks.review_content(file)?)?.len();
        let dir = tasks.evidence_dir(file)?;
        let folder = dir
            .strip_prefix(file.parent().unwrap_or(Path::new("")))
            .unwrap_or(&dir)
            .to_string_lossy();
        let detail = format!("{total} evidência(s) em {folder}/");
        tasks.record_step(file, "evidências", "passed", &detail)?;
        return Ok(vec![
            "Conferência registrada. Resultado: passed.".to_string()
        ]);
    }
    let mut lines: Vec<String> = Vec::new();
    if !pending {
        lines.push("Conferência registrada; resultados sem mudança.".to_string());
    }
    lines.extend(review_lines(place, &waiting, &unreviewed_heading(place)?)?);
    lines.extend(case_lines(place, &waiting)?);
    Ok(lines)
}

/// Traduz os estados novos para os que a tela atual conhece.
#[cfg(feature = "painel")]
pub(crate) fn for_painel(mut state: ReviewState) -> ReviewState {
    state.status = match state.status {
        TO_TEST if state.sha256.is_empty() => MISSING,
        TO_TEST | BLOCKED => TO_REVIEW,
        status => status,
    };
    state
}
