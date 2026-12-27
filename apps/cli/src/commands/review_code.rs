//! Revisão do código das tarefas do fluxo novo: quando ela está pendente, quem decide cada achado
//! e o que o `finish` cobra (SPEC-130, RF-14 e RF-16).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::loops::{self, Observation, Signal, Target};
use super::quick::task_ref;
use super::review::{
    change_paths_of, diff_reviews, matching, persona_exists, review_maps, task_diff, DiffFinding,
    DiffReview, DiffReviewer, ReviewMaps,
};
use super::review_rounds::{enabled, rounds};
use super::task_flow::is_lean;
use crate::changes::task_state;
use crate::harness::Harness;
use crate::head_changes::TaskState;

pub(crate) const REVIEWER: &str = "revisor";
const AGENT_REASON: &str = "decisão do agente, sem mudar o escopo";
const CODE_KEY: &str = "code";
const BLOCKER: &str = "bloqueia";
const FIX_DECISION: &str = "corrigir";
const DIFF_REVIEW: &str = "revisão da diff";
const CODE_REVIEW: &str = "revisão do código";

/// Impedimento do `finish`: nome, detalhe e próximo comando.
type Problem = (&'static str, String, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PendingKind {
    Round,
    Decide,
    Ask,
    Fix,
}

/// O que falta na revisão do código de uma tarefa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pending {
    pub kind: PendingKind,
    pub reason: String,
    pub next: String,
}

impl Pending {
    pub(crate) fn is_for_user(&self) -> bool {
        self.kind == PendingKind::Ask
    }
}

/// A pendência antes do texto: os achados dela e a rodada que falta ou a já gravada.
struct Missing {
    kind: PendingKind,
    findings: Vec<u32>,
    round: u32,
}

fn folder_of(harness: &Harness, spec: &str, task: &str) -> Result<PathBuf> {
    task_ref::checked_folder(&harness.path("tasks")?, spec, task)
}

/// A tarefa passa pela revisão do código: fluxo novo e `review.code` ligada.
pub(crate) fn applies(harness: &Harness, task: &Path) -> Result<bool> {
    Ok(is_lean(task)? && enabled(harness, CODE_KEY)?)
}

/// A persona é a da revisão do código desta tarefa.
pub(crate) fn covers(harness: &Harness, task: &Path, persona: &str) -> Result<bool> {
    Ok(persona == REVIEWER && applies(harness, task)?)
}

fn has_base(harness: &Harness, spec: &str, task: &str) -> Result<bool> {
    Ok(matches!(
        task_state(harness, spec, task)?,
        TaskState::Running(_)
    ))
}

/// Aviso da revisão que não roda porque não há com o que comparar o código.
pub(crate) fn notice(harness: &Harness, spec: &str, task: &str) -> Result<Option<String>> {
    if !applies(harness, &folder_of(harness, spec, task)?)? || has_base(harness, spec, task)? {
        return Ok(None);
    }
    Ok(Some(format!(
        "Revisão do código da {task} não rodou: falta o git ou o commit de base, então não há diff."
    )))
}

/// Uma rodada a mais para o `revisor`, que confere a correção (CB-09).
pub(crate) fn round_limit(harness: &Harness, task: &Path, persona: &str) -> Result<u32> {
    let extra = u32::from(covers(harness, task, persona)?);
    Ok(rounds(harness, "task")? + extra)
}

pub(crate) fn pending(harness: &Harness, spec: &str, task: &str) -> Result<Option<Pending>> {
    let folder = folder_of(harness, spec, task)?;
    if !applies(harness, &folder)? || !has_base(harness, spec, task)? {
        return Ok(None);
    }
    let (diff, hash) = task_diff(harness, spec, task)?;
    if diff.is_empty() {
        return Ok(None);
    }
    let limit = round_limit(harness, &folder, REVIEWER)?;
    let review = diff_reviews(&folder)?
        .into_iter()
        .find(|review| review.persona == REVIEWER);
    Ok(missing(review.as_ref(), &hash, limit).map(|missing| described(&missing, spec, task)))
}

fn missing(review: Option<&DiffReview>, hash: &str, limit: u32) -> Option<Missing> {
    let Some(review) = review else {
        return Some(Missing {
            kind: PendingKind::Round,
            findings: Vec::new(),
            round: 1,
        });
    };
    let last_round = review.round >= limit;
    let numbers = |keep: &dyn Fn(&DiffFinding) -> bool| -> Vec<u32> {
        review
            .findings
            .iter()
            .filter(|finding| finding.severity == BLOCKER && keep(finding))
            .map(|finding| finding.number)
            .collect()
    };
    let by_agent = |finding: &DiffFinding| !last_round && finding.changes_scope == Some(false);
    let to_decide = numbers(&|finding| finding.decision.is_none() && by_agent(finding));
    let to_ask = numbers(&|finding| finding.decision.is_none() && !by_agent(finding));
    let to_fix = numbers(&|finding| {
        let decision = finding.decision.as_deref().unwrap_or_default();
        decision.starts_with(FIX_DECISION)
    });
    let same_diff = review.diff_hash == hash;
    let (kind, findings, round) = if !to_decide.is_empty() {
        (PendingKind::Decide, to_decide, review.round)
    } else if !to_ask.is_empty() {
        (PendingKind::Ask, to_ask, review.round)
    } else if !to_fix.is_empty() && same_diff {
        (PendingKind::Fix, to_fix, review.round)
    } else if !to_fix.is_empty() && !last_round {
        (PendingKind::Round, to_fix, review.round + 1)
    } else {
        return None;
    };
    Some(Missing {
        kind,
        findings,
        round,
    })
}

fn described(missing: &Missing, spec: &str, task: &str) -> Pending {
    let command = format!("diff {spec} {task} --persona {REVIEWER}");
    let round = missing.round;
    let ids = missing
        .findings
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let (reason, next) = match missing.kind {
        PendingKind::Round => (
            format!("falta a rodada {round} do {REVIEWER} na {task}"),
            format!("vostok review brief {command} --rodada {round}, passar o roteiro a um subagente {REVIEWER} e gravar a resposta com vostok review record {command} --rodada {round}"),
        ),
        PendingKind::Decide => (
            format!("achados {ids} do {REVIEWER} para o agente corrigir"),
            format!("vostok review decide {command} <N> corrigir para {ids}, sem --motivo, e corrigir o código"),
        ),
        PendingKind::Ask => (
            format!("achados {ids} do {REVIEWER} para o usuário decidir"),
            format!("mostrar os achados {ids} ao usuário numa só pergunta e gravar cada resposta com vostok review decide {command} <N> corrigir|aceitar|nova-tarefa --motivo \"<palavras do usuário>\""),
        ),
        PendingKind::Fix => (
            format!("achados {ids} a corrigir; a diff não mudou desde a rodada {round}"),
            format!("corrigir os achados {ids} no código"),
        ),
    };
    Pending {
        kind: missing.kind,
        reason,
        next,
    }
}

/// As personas de `diff_reviewers`, sem o `revisor` quando a regra do código já o dispara (CB-08).
pub(crate) fn other_reviewers(harness: &Harness, task: &Path) -> Result<Vec<DiffReviewer>> {
    let mut reviewers = review_maps(harness)?.diff_reviewers;
    if applies(harness, task)? {
        reviewers.retain(|reviewer| reviewer.name != REVIEWER);
    }
    Ok(reviewers)
}

/// Recusas do `finish` pelas revisões da diff: achado que bloqueia, sem decisão ou a corrigir, e o
/// que falta na revisão do código.
pub(crate) fn finish_problems(harness: &Harness, spec: &str, task: &str) -> Result<Vec<Problem>> {
    let folder = folder_of(harness, spec, task)?;
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let reviewers = other_reviewers(harness, &folder)?;
    let mut problems = Vec::new();
    for review in diff_reviews(&folder)? {
        let blocks = reviewers
            .iter()
            .any(|reviewer| reviewer.name == review.persona && reviewer.bloqueia);
        if blocks {
            problems.extend(blocker_problems(&review, spec, task));
        }
    }
    if let Some(pending) = pending(harness, spec, task)? {
        problems.push((CODE_REVIEW, pending.reason, pending.next));
    }
    Ok(problems)
}

fn blocker_problems(review: &DiffReview, spec: &str, task: &str) -> Vec<Problem> {
    let persona = &review.persona;
    let blockers = review.findings.iter().filter(|f| f.severity == BLOCKER);
    blockers
        .filter_map(|finding| match finding.decision.as_deref() {
            None => Some((
                DIFF_REVIEW,
                format!("achado {} de {persona} (bloqueia) sem decisão", finding.number),
                format!(
                    "vostok review decide diff {spec} {task} --persona {persona} {} corrigir|aceitar|nova-tarefa --motivo \"<palavras do usuário>\"",
                    finding.number
                ),
            )),
            Some(decision) if decision.starts_with(FIX_DECISION) => Some((
                DIFF_REVIEW,
                format!(
                    "achado {} de {persona} marcado para corrigir aguarda a nova rodada",
                    finding.number
                ),
                format!(
                    "vostok review brief diff {spec} {task} --persona {persona} --rodada {}",
                    review.round + 1
                ),
            )),
            Some(_) => None,
        })
        .collect()
}

/// Nesta revisão, o agente pode decidir `corrigir` sem as palavras do usuário.
pub(crate) fn decides_alone(
    harness: &Harness,
    spec: &str,
    task: &str,
    persona: &str,
) -> Result<bool> {
    covers(harness, &folder_of(harness, spec, task)?, persona)
}

/// Texto da decisão do agente, ou a recusa que manda perguntar ao usuário (RN-07).
pub(crate) fn agent_reason(
    finding: &DiffFinding,
    decision: &str,
    last_round: bool,
) -> Result<&'static str> {
    let motive = if finding.changes_scope != Some(false) {
        "muda o escopo"
    } else if last_round {
        "última rodada"
    } else if decision != FIX_DECISION {
        "só corrigir dispensa a pergunta"
    } else {
        return Ok(AGENT_REASON);
    };
    bail!(
        "o achado {} precisa do usuário ({motive}); mostre-o e use --motivo \"<palavras do usuário>\"",
        finding.number
    )
}

fn backticked(paths: &[String]) -> String {
    paths
        .iter()
        .map(|path| format!("`{path}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn persona_rows(maps: &ReviewMaps, reviewers: &[DiffReviewer], paths: &[String]) -> Vec<String> {
    let mut rows = Vec::new();
    for reviewer in reviewers {
        let files = matching(&reviewer.quando, paths);
        if !files.is_empty() {
            let blocks = if reviewer.bloqueia { "sim" } else { "não" };
            rows.push(format!(
                "| {} | diff_reviewers | {} | {blocks} | {} |",
                reviewer.name,
                reviewer.momento,
                backticked(&files)
            ));
        }
    }
    for persona in &maps.load_personas {
        let files = matching(&persona.quando, paths);
        if !files.is_empty() {
            rows.push(format!(
                "| {} | load_personas | {} | - | {} |",
                persona.name,
                persona.etapas.join(", "),
                backticked(&files)
            ));
        }
    }
    rows
}

/// Imprime as personas aplicáveis à tarefa pelos arquivos de "Mudar".
pub(crate) fn personas(harness: &Harness, spec: &str, task: &str) -> Result<()> {
    let maps = review_maps(harness)?;
    if let Some(missing) = maps
        .diff_reviewers
        .iter()
        .find(|reviewer| !persona_exists(harness, &reviewer.name))
    {
        bail!(
            "persona '{}' de diff_reviewers não encontrada em personas/ nem em personas/custom/",
            missing.name
        );
    }
    let paths = change_paths_of(harness, spec, task)?;
    let folder = folder_of(harness, spec, task)?;
    let mut rows = persona_rows(&maps, &other_reviewers(harness, &folder)?, &paths);
    if applies(harness, &folder)? {
        rows.insert(
            0,
            format!(
                "| {REVIEWER} | review.{CODE_KEY} | after_check | sim | {} |",
                backticked(&paths)
            ),
        );
    }
    if rows.is_empty() {
        println!("Nenhuma persona aplicável à {task}.");
        return Ok(());
    }
    println!("### Personas da {task}\n");
    println!("| Persona | Mapa | Momento ou etapas | Bloqueia | Arquivos |");
    println!("|---|---|---|---|---|");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

pub(crate) fn open_blockers(findings: &[DiffFinding]) -> usize {
    findings
        .iter()
        .filter(|finding| finding.severity == BLOCKER)
        .filter(|finding| {
            finding
                .decision
                .as_deref()
                .unwrap_or(FIX_DECISION)
                .starts_with(FIX_DECISION)
        })
        .count()
}

pub(crate) fn stalled_rounds(previous: Option<&DiffReview>, round: u32, open: usize) -> u32 {
    match previous {
        Some(previous)
            if round > previous.round && open > 0 && open >= open_blockers(&previous.findings) =>
        {
            previous.stalled + 1
        }
        _ => 0,
    }
}

pub(crate) fn stalled_observation(
    flow: &str,
    task_id: &str,
    persona: &str,
    open: usize,
    stalled: u32,
) -> Observation {
    Observation {
        signal: Signal::StalledRound,
        target: Target::Gate(format!("revisão {flow}")),
        signature: loops::signature(&[task_id, persona]),
        count: stalled + 1,
        detail: format!(
            "{task_id} com {persona}: {open} bloqueia abertos em {} rodadas seguidas",
            stalled + 1
        ),
    }
}
