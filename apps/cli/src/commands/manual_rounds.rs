//! Volta de um caso manual para teste e as rodadas anteriores guardadas, cada uma com o resultado, as
//! notas e os anexos dela (SPEC-135, RF-15, RF-16).

use std::cell::OnceCell;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::evidence_marks::{MarkList, Marks};
use super::manual_progress::{Attachment, Case, Progress, Stage};
use super::manual_report::decision_of;
use super::manual_round_file::{kept_path, rounds, write_round, Decided, Round, FOLDER};
use super::quick::task_ref::{joined, spec_of};
use super::review_file::{last_of, ReviewMark, ReviewRecord};
use super::task::{
    evidence_id, is_task_folder, normalized_reason, rejected_of, status_of, task_id_of, utc_now,
    write_rejected, EvidenceEntry, TaskDoc, Tasks,
};

const STEP: &str = "novo teste";
const AUTHOR: &str = "vostok";
const NOTHING: &str = "; nada foi gravado";

/// Marcas do `Antes:` que só estavam na decisão: o antes não pode ser refeito.
fn keep_before(progress: &mut Progress, decision: &Marks) -> Result<()> {
    let before = &progress.before;
    if !before.missing_reason.is_empty() {
        return Ok(());
    }
    let mut cells = vec![before.marks.cell()];
    for item in decision.items() {
        let is_new = item.list == MarkList::Before && before.marks.mark_of(item).is_none();
        if let Some(mark) = decision.mark_of(item).filter(|_| is_new) {
            cells.push(format!("{item}:{}", mark.as_str()));
        }
    }
    progress.before.marks =
        Marks::parse_cell(&cells.join(" ")).context("marcas do 'Antes:' inválidas")?;
    Ok(())
}

/// Deixa só o antes para a rodada nova.
fn clean(progress: &mut Progress, round: &Round, decided: &Decided, reason: &str) -> Result<()> {
    if decided.same_script {
        keep_before(progress, &round.marks)?;
    }
    progress.marks = Marks::default();
    progress.notes.retain(|item, _| item.starts_with('A'));
    progress.attachments.retain(|item| !round.holds(item));
    progress.tested_code.clear();
    progress.retest_reason = reason.to_string();
    Ok(())
}

/// Guarda a rodada da decisão e limpa o andamento. A mesma decisão não vira outra rodada, para uma
/// volta interrompida poder ser repetida.
fn store(case: &Case, decided: &Decided, reason: &str) -> Result<u32> {
    let mut number = 0;
    case.update(|progress| {
        let existing = rounds(case)?;
        let last = existing.last().map_or(0, |round| round.number);
        let same = existing
            .into_iter()
            .find(|round| round.is_of(&decided.record));
        if let Some(round) = same {
            number = round.number;
            let cleaned = progress.tested_code.is_empty()
                && progress.retest_reason == reason
                && !progress.attachments.iter().any(|item| round.holds(item));
            return if cleaned {
                Ok(())
            } else {
                clean(progress, &round, decided, reason)
            };
        }
        number = last + 1;
        // Com outro roteiro, `progress` já veio sem as notas e as marcas que a decisão julgou.
        let round = write_round(case, number, &case.stored()?, decided)?;
        clean(progress, &round, decided, reason)
    })?;
    Ok(number)
}

/// Leva para cada rodada os anexos dela que ainda estão no lugar antigo. O que já está na rodada
/// nunca faz mover outro: a mesma foto salva de novo pelo usuário é resultado novo.
fn move_attachments(case: &Case) -> Result<()> {
    if !case.folder().join(FOLDER).is_dir() {
        return Ok(());
    }
    let _lock = case.lock()?;
    let progress = case.load()?.progress;
    for round in rounds(case)? {
        for listed in &round.attachments {
            let attachment = &listed.attachment;
            let kept = kept_path(case, round.number, &attachment.file);
            let in_use = |item: &Attachment| {
                item.stage == Stage::After
                    && case.stage_folder(Stage::After).join(&item.file) == listed.path
            };
            if listed.path == kept || progress.attachments.iter().any(in_use) {
                continue;
            }
            if let Some(folder) = kept.parent() {
                fs::create_dir_all(folder)
                    .with_context(|| format!("não foi possível criar {}", folder.display()))?;
            }
            fs::rename(&listed.path, &kept)
                .with_context(|| format!("não foi possível mover {}", listed.path.display()))?;
        }
    }
    Ok(())
}

/// Caso com decisão a retirar.
struct Returning<'a> {
    tasks: &'a Tasks,
    file: &'a Path,
    id: String,
    case: Case,
    decided: Decided,
}

impl Returning<'_> {
    /// Primeiro a tarefa deixa de poder ser finalizada; depois o teste é guardado, e só então a decisão
    /// cai: numa queda, ele existe num dos dois lugares.
    fn send_back(&self, reason: &str) -> Result<u32> {
        let (tasks, file, name) = (self.tasks, self.file, self.case.name());
        await_user(tasks, file, "caso manual de volta para teste")?;
        let number = store(&self.case, &self.decided, reason)?;
        tasks.append_review(
            file,
            ReviewRecord {
                id: self.id.clone(),
                mark: ReviewMark::Withdrawn,
                date: utc_now(),
                text: reason.to_string(),
                marks: String::new(),
                ..self.decided.record.clone()
            },
        )?;
        let mut rejected = rejected_of(file);
        if rejected.iter().any(|other| other == name) {
            rejected.retain(|other| other != name);
            write_rejected(file, &rejected)?;
        }
        move_attachments(&self.case)?;
        let detail = format!("{} {name}: {reason}", self.id);
        tasks.append_record_row(file, STEP, AUTHOR, &detail)?;
        Ok(number)
    }
}

/// Devolve à conferência a tarefa que já estava pronta para finalizar.
pub(crate) fn await_user(tasks: &Tasks, file: &Path, detail: &str) -> Result<()> {
    let doc = TaskDoc::at(file);
    if doc.get("evidence_result")? == "passed" {
        doc.set("evidence_result", "pending")?;
    }
    if status_of(file) != tasks.status.executed {
        return Ok(());
    }
    let awaiting = &tasks.status.awaiting_review;
    doc.set("status", awaiting)?;
    tasks.record_step(file, "execução", awaiting, detail)
}

/// Guarda no caso a impressão do código que o usuário testou, para a volta saber se ele mudou.
pub(crate) fn remember_code(tasks: &Tasks, file: &Path, name: &str) -> Result<()> {
    let content = tasks.review_content(file)?;
    let case = tasks.manual_case(&content, &tasks.evidence_dir(file)?, name)?;
    let code = tasks.code_fingerprint(file)?;
    case.update(|progress| {
        progress.tested_code = code;
        Ok(())
    })?;
    Ok(())
}

/// O que é lido uma vez só para todos os casos da volta.
struct Scene<'t> {
    tasks: &'t Tasks,
    file: &'t Path,
    content: String,
    dir: PathBuf,
    history: Vec<ReviewRecord>,
    code: OnceCell<String>,
}

impl<'t> Scene<'t> {
    fn read(tasks: &'t Tasks, file: &'t Path, content: String) -> Result<Self> {
        Ok(Self {
            dir: tasks.evidence_dir(file)?,
            history: tasks.history(file, &content)?,
            code: OnceCell::new(),
            tasks,
            file,
            content,
        })
    }

    fn code(&self) -> Result<&str> {
        if let Some(code) = self.code.get() {
            return Ok(code);
        }
        let code = self.tasks.code_fingerprint(self.file)?;
        Ok(self.code.get_or_init(|| code))
    }

    fn returning(
        &self,
        id: String,
        entry: &EvidenceEntry,
        record: &ReviewRecord,
    ) -> Result<Returning<'t>> {
        let found = self
            .tasks
            .evidence_content(&self.content, &self.dir, entry)?;
        let case = self
            .tasks
            .manual_case(&self.content, &self.dir, &entry.name)?;
        let is_current = found.hashes.matches(&record.hash);
        Ok(Returning {
            tasks: self.tasks,
            file: self.file,
            id,
            decided: Decided {
                is_current,
                same_script: is_current || case.has_same_script()?,
                record: record.clone(),
            },
            case,
        })
    }

    /// Devolve o caso recusado ou bloqueado cujo código mudou; `None` quando ele fica como está.
    fn after_fix(&self, id: String, entry: &EvidenceEntry) -> Result<Option<u32>> {
        let case = self
            .tasks
            .manual_case(&self.content, &self.dir, &entry.name)?;
        move_attachments(&case)?;
        let Some(record) = last_of(&self.history, &entry.name) else {
            return Ok(None);
        };
        let reason = match record.mark {
            ReviewMark::Rejected => format!("corrigido depois da recusa: {}", record.text),
            ReviewMark::Blocked => format!("o código mudou depois do bloqueio: {}", record.text),
            _ => return Ok(None),
        };
        let tested = case.load()?.progress.tested_code;
        if !tested.is_empty() && tested == self.code()? {
            return Ok(None);
        }
        self.returning(id, entry, record)?
            .send_back(&reason)
            .map(Some)
    }
}

/// Devolve para teste os casos recusados e bloqueados depois de o código mudar; os aprovados ficam.
/// O erro de um caso não segura os outros: ele sai no fim, com os que já voltaram na tela.
pub(crate) fn return_after_fix(tasks: &Tasks, file: &Path) -> Result<Vec<(String, u32)>> {
    if !is_task_folder(file) {
        return Ok(Vec::new());
    }
    let content = tasks.review_content(file)?;
    let entries = tasks.evidence_entries(&content)?;
    let manual = tasks.manual_kind();
    if entries.iter().all(|entry| entry.kind != manual) {
        return Ok(Vec::new());
    }
    let scene = Scene::read(tasks, file, content)?;
    let (mut returned, mut errors) = (Vec::new(), Vec::new());
    for (index, entry) in entries.iter().enumerate() {
        if entry.kind != manual {
            continue;
        }
        let id = evidence_id(index);
        let label = format!("{id} {}", entry.name);
        match scene.after_fix(id, entry) {
            Ok(Some(number)) => returned.push((label, number)),
            Ok(None) => {}
            Err(error) => errors.push(format!("{label}: {error:#}")),
        }
    }
    if errors.is_empty() {
        return Ok(returned);
    }
    print_returned(file, &returned);
    bail!(
        "a volta para teste não terminou; corrija e rode de novo:\n{}",
        errors.join("\n")
    )
}

pub(crate) fn print_returned(file: &Path, returned: &[(String, u32)]) {
    if returned.is_empty() {
        return;
    }
    let cases: Vec<String> = returned
        .iter()
        .map(|(label, number)| format!("{label} (rodada {number} guardada)"))
        .collect();
    println!(
        "Voltaram para teste: {}. Peça o novo teste ao usuário: vostok task manual {}",
        cases.join(", "),
        joined(&spec_of(file), &task_id_of(file), " ")
    );
}

/// Chamado antes de gravar no caso: com a recusa ou o bloqueio sem valer mais para o conteúdo atual, o
/// que chega é de outro teste, e o anterior vai para a rodada dele, cujo número é devolvido.
pub(crate) fn begin_new_test(tasks: &Tasks, file: &Path, name: &str) -> Result<Option<u32>> {
    let content = tasks.review_content(file)?;
    let entries = tasks.evidence_entries(&content)?;
    let scene = Scene::read(tasks, file, content)?;
    let found = entries.iter().enumerate().find(|(_, e)| e.name == name);
    let (Some((index, entry)), Some(record)) = (found, last_of(&scene.history, name)) else {
        return Ok(None);
    };
    if !matches!(record.mark, ReviewMark::Rejected | ReviewMark::Blocked) {
        return Ok(None);
    }
    let returning = scene.returning(evidence_id(index), entry, record)?;
    if returning.decided.is_current {
        return Ok(None);
    }
    let reason = format!("o caso mudou depois da decisão: {}", record.text);
    returning.send_back(&reason).map(Some)
}

/// Aceite que uma volta interrompida já guardou numa rodada, mas não chegou a retirar.
fn unfinished<'r>(case: &Case, history: &'r [ReviewRecord]) -> Result<Option<&'r ReviewRecord>> {
    let last = last_of(history, case.name()).filter(|last| last.mark == ReviewMark::Accepted);
    let Some(record) = last else {
        return Ok(None);
    };
    let is_kept = rounds(case)?.iter().any(|round| round.is_of(record));
    Ok(is_kept.then_some(record))
}

/// Devolve para teste um caso aprovado, a pedido.
pub(crate) fn retest(tasks: &Tasks, file: &Path, name: &str, reason: &str) -> Result<u32> {
    let reason = normalized_reason(reason);
    if reason.is_empty() {
        bail!("--retest exige o motivo do novo teste{NOTHING}");
    }
    let status = status_of(file);
    let task = task_id_of(file);
    if tasks.status.closed(&status) {
        bail!("a tarefa {task} está com status '{status}'; o caso não volta para teste{NOTHING}");
    }
    let content = tasks.review_content(file)?;
    let entries = tasks.evidence_entries(&content)?;
    let found = entries
        .iter()
        .enumerate()
        .find(|(_, entry)| entry.name == name);
    let Some((index, entry)) = found else {
        bail!("'{name}' não é uma evidência desta tarefa{NOTHING}");
    };
    let (id, reviews) = (evidence_id(index), tasks.reviews(file, &content)?);
    let scene = Scene::read(tasks, file, content)?;
    let current = tasks.evidence_content(&scene.content, &scene.dir, entry)?;
    let case = tasks.manual_case(&scene.content, &scene.dir, name)?;
    let valid = decision_of(&reviews, name, &current.hashes);
    let Some(record) =
        valid.map_or_else(|| unfinished(&case, &scene.history), |it| Ok(Some(it)))?
    else {
        bail!("{id} {name} já está para testar{NOTHING}");
    };
    if record.mark != ReviewMark::Accepted {
        bail!(
            "{id} {name} volta sozinho depois da correção; para tirar uma decisão registrada por engano, use vostok task evidence {} --undo {id} --motivo \"<motivo do usuário>\"{NOTHING}",
            joined(&spec_of(file), &task, " ")
        );
    }
    scene.returning(id, entry, record)?.send_back(&reason)
}
