//! Quem confere cada evidência da tarefa marcada sob o aval: a máquina grava as aprovadas e deixa ao
//! usuário só as que ela não decide (SPEC-110, RF-13 a RF-17).

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Result};

use super::standing::{
    covered, expired, is_marked, rejected_before, retire, Scene, APPROVED_TEXT, EXPIRED_TEXT,
};
use super::verdict::{Status, Verdict};
use super::{approved, command, verdict_of};
use crate::commands::autonomy::level::Standing;
use crate::commands::autonomy::{level_story, record::Target, scope};
use crate::commands::manual_pending::{self, Waits, BLOCKED, TO_TEST};
use crate::commands::quick::task_ref;
use crate::commands::review_file::ReviewRecord;
use crate::commands::spec::{evidence_review, TaskGate};
use crate::commands::spec_ready::COORDINATOR;
use crate::commands::task::{
    evidence_id, status_of, utc_now, EvidenceEntry, ReviewAction, ReviewOrigin, ReviewRequest,
    TaskDoc, Tasks,
};
use crate::harness::Harness;

const REJECTED_BEFORE: &str = "recusada antes pelo usuário";

/// Evidências que só o usuário decide, com o motivo de cada uma.
pub(crate) struct Pending {
    by_user: Vec<Waiting>,
}

impl Pending {
    pub(crate) fn is_for_user(&self) -> bool {
        !self.by_user.is_empty()
    }

    /// `EV-02, vídeo; EV-03, manual`.
    pub(crate) fn listed(&self) -> String {
        let items: Vec<String> = self
            .by_user
            .iter()
            .map(|item| format!("{}, {}", item.id, item.reason))
            .collect();
        items.join("; ")
    }

    /// IDs das que já dá para conferir.
    fn generated(&self) -> Vec<&str> {
        self.by_user
            .iter()
            .filter(|item| !item.is_case)
            .map(|item| item.id.as_str())
            .collect()
    }
}

/// O que o `task advance` mostra ao parar pelo usuário.
pub(crate) enum UserStop {
    Review {
        reason: String,
        ids: String,
    },
    /// Só há caso por testar ou bloqueado: não há o que conferir ainda.
    Cases,
}

/// A máquina só grava com o aval ativo; o parado ainda deixa a evidência manual com o usuário.
fn machine_mode(tasks: &Tasks, file: &Path) -> Result<bool> {
    if evidence_review(&tasks.harness) != COORDINATOR || !covered(tasks, file)? {
        return Ok(false);
    }
    let (spec, task) = approved::ids_of(file);
    let active = |target: &Target| {
        scope::effective_standing(&tasks.harness, target)
            .is_ok_and(|standing| standing == Standing::Active)
    };
    let by_spec = !task_ref::is_quick_id(&spec) && active(&Target::Spec(spec.clone()));
    let by_story =
        || level_story::of_task(&tasks.harness, &spec, &task).is_some_and(|story| active(&story));
    Ok(by_spec || by_story() || active(&Target::Task { spec, task }))
}

/// Grava a aprovação da máquina em cada evidência que ela decide sozinha.
pub(crate) fn record(tasks: &Tasks, file: &Path, verdicts: &[Verdict]) -> Result<()> {
    if !machine_mode(tasks, file)? {
        return Ok(());
    }
    let (spec, task) = approved::ids_of(file);
    let scene = Scene::read(tasks, file)?;
    for (entry, verdict) in scene.entries.iter().zip(verdicts) {
        if refusal(&scene.history, entry, verdict).is_some()
            || scene.to_decide(tasks, entry)?.is_none()
        {
            continue;
        }
        tasks.record_review(&ReviewRequest {
            spec: &spec,
            task: &task,
            evidence: &verdict.evidencia,
            action: ReviewAction::Accept,
            text: APPROVED_TEXT,
            marks: None,
            origin: ReviewOrigin::Oraculo,
            expected_hash: None,
        })?;
        println!(
            "{} {}: {APPROVED_TEXT} ({}).",
            verdict.evidencia,
            verdict.arquivo,
            verdict.oraculo.name()
        );
    }
    Ok(())
}

/// Por que a máquina não registra a evidência, ou `None` quando ela a aprova.
fn refusal(history: &[ReviewRecord], entry: &EvidenceEntry, verdict: &Verdict) -> Option<String> {
    let for_user = |reason: &str| Some(format!("{reason}; a conferência é do usuário."));
    match verdict.resultado {
        Status::Reprovou => Some(verdict.problems.join(" ")),
        Status::Humano => for_user(verdict.human_reason(entry)),
        Status::Passou if rejected_before(history, &entry.name) => for_user(REJECTED_BEFORE),
        Status::Passou => None,
    }
}

/// Origem da conferência autônoma: na tarefa marcada ela vira a da máquina, e só depois de todas as
/// evidências pedidas passarem (RF-15).
pub(crate) fn autonomous(tasks: &Tasks, file: &Path, given: &[String]) -> Result<ReviewOrigin> {
    if given.is_empty() || !is_marked(file) {
        return Ok(ReviewOrigin::Autonoma);
    }
    let content = tasks.review_content(file)?;
    let (spec, task) = approved::ids_of(file);
    let history = tasks.history(file, &content)?;
    let entries = tasks.evidence_entries(&content)?;
    let verdicts = command::verdicts(tasks, &spec, &task, &[])?;
    let mut names = BTreeSet::new();
    for item in given {
        names.insert(tasks.resolve_evidence(&content, &task, item)?.1);
    }
    let mut refused = Vec::new();
    let mut approved = Vec::new();
    for (entry, verdict) in entries.iter().zip(verdicts) {
        if !names.contains(&entry.name) {
            continue;
        }
        match refusal(&history, entry, &verdict) {
            Some(reason) => {
                refused.push(format!("- {} {}: {reason}", verdict.evidencia, entry.name))
            }
            None => approved.push(verdict),
        }
    }
    if !refused.is_empty() {
        bail!(
            "a máquina não confirma o que foi pedido:\n{}\nNada foi registrado.",
            refused.join("\n")
        );
    }
    retire(tasks, file, Some(&names))?;
    let dir = tasks.evidence_dir(file)?;
    for mut verdict in approved {
        verdict.store(&dir, utc_now())?;
    }
    Ok(ReviewOrigin::Oraculo)
}

/// Evidência que pede conferência e não tem uma válida, com quem a decide.
struct Waiting {
    id: String,
    name: String,
    reason: String,
    by_user: bool,
    /// Caso manual por testar ou bloqueado: não há o que conferir ainda.
    is_case: bool,
}

/// Motivo do caso que espera teste ou desbloqueio.
fn reason_of(case: &manual_pending::Waiting) -> Option<String> {
    match &case.waits {
        Waits::Review => None,
        Waits::Test => Some(TO_TEST.to_string()),
        Waits::Blocked(reason) => Some(format!("{BLOCKED}: {reason}")),
    }
}

/// A reprovada e a automática sem arquivo ficam de fora: quem as resolve é uma nova geração.
fn waiting(tasks: &Tasks, file: &Path) -> Result<Vec<Waiting>> {
    let machine = machine_mode(tasks, file)?;
    let scene = Scene::read(tasks, file)?;
    let cases = manual_pending::only_user(tasks, file)?;
    let mut waiting = Vec::new();
    for (index, entry) in scene.entries.iter().enumerate() {
        let id = evidence_id(index);
        if let Some(reason) = cases.iter().find(|case| case.id == id).and_then(reason_of) {
            waiting.push(Waiting {
                id,
                name: entry.name.clone(),
                reason,
                by_user: true,
                is_case: true,
            });
            continue;
        }
        if scene.to_decide(tasks, entry)?.is_none() {
            continue;
        }
        let verdict = verdict_of(tasks, &scene.dir, &id, entry)?;
        let (reason, by_user) = match verdict.resultado {
            Status::Humano => (verdict.human_reason(entry), true),
            Status::Passou if rejected_before(&scene.history, &entry.name) => {
                (REJECTED_BEFORE, true)
            }
            Status::Passou => (verdict.label, !machine),
            Status::Reprovou => continue,
        };
        waiting.push(Waiting {
            id,
            name: entry.name.clone(),
            reason: reason.to_string(),
            by_user,
            is_case: false,
        });
    }
    Ok(waiting)
}

/// O que a tarefa ainda espera do usuário; `None` fora da tarefa marcada sob o aval.
pub(crate) fn pending(tasks: &Tasks, file: &Path) -> Result<Option<Pending>> {
    if !covered(tasks, file)? {
        return Ok(None);
    }
    let by_user = waiting(tasks, file)?
        .into_iter()
        .filter(|item| item.by_user)
        .collect();
    Ok(Some(Pending { by_user }))
}

/// Problema de cada evidência sem conferência válida, com o próximo comando: a tarefa não conclui só
/// porque `evidence_result` ficou `passed` antes de o arquivo, a conferência ou o aval mudarem.
pub(super) fn finish_problems(
    tasks: &Tasks,
    file: &Path,
    ids: &str,
) -> Result<Vec<(String, String)>> {
    let again = format!("vostok task evidence {ids}");
    let expired = expired(tasks, file)?;
    let mut problems: Vec<(String, String)> = expired
        .iter()
        .map(|(id, name)| (format!("{id} {name}: {EXPIRED_TEXT}"), again.clone()))
        .collect();
    if !covered(tasks, file)? {
        return Ok(problems);
    }
    let hint = tasks.version_hint(file, &approved::ids_of(file).0)?;
    for item in waiting(tasks, file)? {
        if expired.iter().any(|(id, _)| *id == item.id) {
            continue;
        }
        let next = if item.is_case {
            format!("vostok task manual {ids}")
        } else if item.by_user {
            format!("{again} --reviewed {}{hint}", item.id)
        } else {
            again.clone()
        };
        let detail = format!(
            "{} {}: sem conferência válida ({})",
            item.id, item.name, item.reason
        );
        problems.push((detail, next));
    }
    Ok(problems)
}

/// A parada do `task advance` pelo usuário; `None` quando não falta nada dele.
pub(crate) fn user_stop(tasks: &Tasks, file: &Path) -> Result<Option<UserStop>> {
    let Some(pending) = pending(tasks, file)?.filter(Pending::is_for_user) else {
        return Ok(None);
    };
    let ids = pending.generated().join(", ");
    if ids.is_empty() {
        return Ok(Some(UserStop::Cases));
    }
    let (_, task) = approved::ids_of(file);
    Ok(Some(UserStop::Review {
        reason: format!(
            "aguardando conferência do usuário: {task} ({})",
            pending.listed()
        ),
        ids,
    }))
}

/// A tarefa só anda depois do usuário. A evidência pendente deixa a tarefa em `validating`, e o
/// portão de finalizar voltaria a cada chamada.
pub(crate) fn waits_for_user(tasks: &Tasks, file: &Path) -> Result<bool> {
    let status = status_of(file);
    let awaiting = status == tasks.status.awaiting_review;
    let validating = status == tasks.status.validating
        && TaskDoc::at(file)
            .get("evidence_result")
            .is_ok_and(|result| result == "pending");
    if !awaiting && !validating {
        return Ok(false);
    }
    if !manual_pending::only_user(tasks, file)?.is_empty() {
        return Ok(true);
    }
    Ok(match pending(tasks, file)? {
        Some(pending) => pending.is_for_user(),
        None => awaiting && evidence_review(&tasks.harness) != COORDINATOR,
    })
}

/// IDs das tarefas da spec que esperam o usuário.
pub(crate) fn on_user(
    harness: &Harness,
    spec_id: &str,
    gates: &[TaskGate],
) -> Result<BTreeSet<String>> {
    let tasks = Tasks::new(harness.clone())?;
    let mut waiting = BTreeSet::new();
    for gate in gates {
        if [&tasks.status.awaiting_review, &tasks.status.validating].contains(&&gate.status)
            && waits_for_user(&tasks, &tasks.task_file(spec_id, &gate.id))?
        {
            waiting.insert(gate.id.clone());
        }
    }
    Ok(waiting)
}
