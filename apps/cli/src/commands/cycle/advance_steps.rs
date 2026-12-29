//! Etapas mecânicas do `task advance` e a classificação de cada parada (SPEC-111, TASK-05).

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use super::advance::Run;
use super::outcome::StopKind;
use super::proof::{Marking, PendingCriterion};
use crate::commands::manual_pending::{self, stop_text, Waiting, Waits};
use crate::commands::oracle::review::{self, UserStop};
use crate::commands::review::{change_paths_of, diff_reviews, matching};
use crate::commands::review_code::{other_reviewers, Pending};
use crate::commands::spec::evidence_review;
use crate::commands::task::{is_task_folder, rejected_of, status_of, ReviewState, TaskDoc, Tasks};
use crate::support::config_get;

const TESTS: &str = "testes";
const REGRESSION: &str = "regressão";
const EVIDENCE: &str = "evidências";
const PERSIST: &str = "persistência";
pub(super) const CRITERIA: &str = "critérios";
const FILES: &str = "arquivos";
const DIFF_REVIEW: &str = "revisão da diff";
pub(super) const FAILED_HASH_KEY: &str = "tests_failed_hash";
const SENSITIVE_REFUSAL: &str = "dado sensível nas evidências de ";
const RELAYED_OUT: [&str; 2] = ["Próximo:", "Parar:"];
const DECIDE: &str = "vostok review decide";
const LOOPS_TITLE: &str = "## Voltas detectadas";
const LOOPS_LINES: [&str; 3] = ["- ", "Freio:", "Proposta:"];
const BUILD_TITLE: &str = "## Espaço de build";
const BUILD_LAST: &str = "Para não limpar automaticamente";
const BEFORE_DONE: &str = "before_done";
const COORDINATOR: &str = "coordenador";
const REJECTED_STATUS: &str = "recusada";
const TO_REVIEW_STATUS: &str = "a conferir";

const AGAIN: &str = "depois, vostok task advance {spec} {task}";
const TESTS_REASON: &str =
    "testes: a tentativa {attempts} de {max} falhou; saída em validation/tests.out";
const TESTS_NEXT: &str = "corrigir o código de \"Mudar\" e rodar de novo vostok task advance {spec} {task}; sem mudança no código, os testes não rodam de novo";
const SENSITIVE_REASON: &str = "persistência: dado sensível nas evidências de {task}";
const SENSITIVE_NEXT: &str = "mostrar os achados ao usuário e, com a decisão dele, rodar vostok task persist {spec} {task} com --redact, --exclude ou --accept <arquivo>; {again}";
const GUIDE_NEXT: &str = "preencher os campos do guia e revisar os binários listados (vostok task persist {spec} {task} --reviewed <arquivo>=<agente|usuário>); {again}";
const REJECTED_REASON: &str = "evidências: {ids} recusada(s) pelo usuário";
const REJECTED_NEXT: &str = "refazer {ids} pelo motivo da recusa, rodar vostok task evidence {spec} {task} --antecipada e depois vostok task advance {spec} {task}";
const REJECTED_CASE: &str = "; se a correção foi fora dos arquivos de Mudar, pedir ao usuário o novo teste (vostok task manual {spec} {task}) e gravar a resposta dele";
const USER_REVIEW_REASON: &str = "evidências: {ids} a conferir pelo usuário";
const USER_REVIEW_NEXT: &str = "mostrar {ids} ao usuário e, com a resposta dele, rodar vostok task evidence {spec} {task} --reviewed <EV-NN>{version} ou --rejected <EV-NN> --motivo \"<palavras do usuário>\"; {again}";
const COORDINATOR_REASON: &str = "evidências: {ids} a conferir pelo coordenador";
const COORDINATOR_NEXT: &str = "conferir {ids} e rodar vostok task evidence {spec} {task} --reviewed <EV-NN> --origem autonoma; {again}";
const TEST_REASON: &str = "evidências: {cases}";
const TEST_NEXT: &str = "pedir ao usuário o teste de {ids} (vostok task manual {spec} {task}); com a resposta, gravar com vostok task evidence {spec} {task} --reviewed <EV-NN>{version}, --rejected <EV-NN> ou --blocked <EV-NN>; {again}";
const CRITERIA_REASON: &str = "critérios: {count} de {task} sem marcar";
const CRITERIA_NEXT: &str =
    "conferir os critérios {ids} e rodar vostok task mark-criteria {spec} {task} {args}; {again}";
const CRITERIA_FIX_NEXT: &str = "corrigir a prova dos critérios listados; {again}";
const BEFORE_DONE_REASON: &str =
    "revisão before_done: {persona} ainda não revisou a diff de {task}";
const BEFORE_DONE_NEXT: &str = "vostok review brief diff {spec} {task} --persona {persona} --rodada 1 e seguir a revisão da skill finish-task; {again}";
const CRITERIA_HEADER: &str = "Critérios sem marcar de {task}:";
const MARK_HINT: &str =
    "Sem prova ligada, o agente confere e marca: vostok task mark-criteria {spec} {task} {args}";

/// Impedimento do `finish`: nome, detalhe e próximo comando.
pub(super) type Problem = (&'static str, String, String);

pub(super) struct Stop {
    pub kind: StopKind,
    pub reason: String,
    pub next: String,
}

/// A tarefa em avanço e o modo da chamada.
pub(super) struct Call<'a> {
    pub tasks: &'a Tasks,
    pub spec: &'a str,
    pub task: &'a str,
    pub file: &'a Path,
    pub run: &'a Run,
}

impl Call<'_> {
    pub(super) fn fill(&self, template: &str) -> String {
        template
            .replace("{again}", AGAIN)
            .replace("{spec}", self.spec)
            .replace("{task}", self.task)
    }

    fn stop(&self, kind: StopKind, reason: &str, next: &str) -> Stop {
        Stop {
            kind,
            reason: self.fill(reason),
            next: self.fill(next),
        }
    }

    fn state(&self, key: &str) -> String {
        TaskDoc::at(self.file).get(key).unwrap_or_default()
    }
}

pub(super) enum Step {
    Ran,
    Stop(Stop),
}

pub(super) struct Child {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Child {
    pub(super) fn code(&self) -> i32 {
        self.code
    }
}

/// Roda o próprio `vostok` num processo filho; com `relay`, repassa a saída sem o próximo passo
/// do filho, porque o próximo que vale é o do `task advance`.
pub(super) fn vostok(call: &Call, args: &[&str]) -> Result<Child> {
    let root = &call.tasks.harness.root;
    let exe = std::env::current_exe().context("não foi possível achar o executável do vostok")?;
    let output = Command::new(exe)
        .args(args)
        .current_dir(root.parent().unwrap_or(root))
        .output()
        .with_context(|| format!("não foi possível rodar vostok {}", args.join(" ")))?;
    let child = Child {
        code: output.status.code().unwrap_or(1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    };
    call.run
        .blocks
        .borrow_mut()
        .extend(blocks_of(&child.stdout));
    if call.run.relay {
        child
            .stdout
            .lines()
            .filter(|line| !RELAYED_OUT.iter().any(|prefix| line.starts_with(prefix)))
            .for_each(|line| println!("{line}"));
        eprint!("{}", child.stderr);
    }
    Ok(child)
}

/// Blocos `## Voltas detectadas` e `## Espaço de build` da saída, sem as linhas em volta.
fn blocks_of(stdout: &str) -> Vec<String> {
    let lines: Vec<&str> = stdout.lines().collect();
    let mut blocks = Vec::new();
    for (start, title) in lines.iter().enumerate() {
        let body = &lines[start + 1..];
        let size = match *title {
            LOOPS_TITLE => body
                .iter()
                .take_while(|line| LOOPS_LINES.iter().any(|prefix| line.starts_with(prefix)))
                .count(),
            BUILD_TITLE => body
                .iter()
                .position(|line| line.starts_with(BUILD_LAST))
                .map_or(body.len(), |last| last + 1),
            _ => continue,
        };
        blocks.push(lines[start..=start + size].join("\n"));
    }
    blocks
}

fn step_command(name: &str) -> Option<&'static str> {
    match name {
        TESTS => Some("tests"),
        REGRESSION => Some("regression"),
        EVIDENCE => Some("evidence"),
        PERSIST => Some("persist"),
        _ => None,
    }
}

/// Resolve o impedimento: roda a etapa mecânica uma vez por chamada ou diz quem precisa agir.
pub(super) fn step(call: &Call, problem: &Problem, ran: &mut Vec<&'static str>) -> Result<Step> {
    let name = problem.0;
    if name == TESTS
        && call.state("tests_result") == "failed"
        && call.state(FAILED_HASH_KEY) == call.tasks.code_fingerprint(call.file)?
    {
        return Ok(Step::Stop(tests_stop(call)?));
    }
    if name == EVIDENCE && stops_at_evidence(call)? {
        return Ok(Step::Stop(evidence_stop(call, problem, ran)?));
    }
    let Some(command) = step_command(name).filter(|_| !ran.contains(&name)) else {
        return Ok(Step::Stop(generic(call, problem, ran)));
    };
    ran.push(name);
    let child = vostok(call, &["task", command, call.spec, call.task])?;
    after_step(call, name, &child)
}

/// A pendente que a máquina decide segue para uma nova geração, em vez de parar.
fn stops_at_evidence(call: &Call) -> Result<bool> {
    let evidence = call.state("evidence_result");
    if evidence == "pending" {
        let pending = review::pending(call.tasks, call.file)?;
        return Ok(pending.is_none_or(|pending| pending.is_for_user()));
    }
    Ok(evidence == "failed" && !rejected_of(call.file).is_empty())
}

fn after_step(call: &Call, name: &str, child: &Child) -> Result<Step> {
    let blocked = status_of(call.file) == call.tasks.status.blocked;
    if name == TESTS && child.code != 0 && call.state("tests_result") == "failed" && !blocked {
        let fingerprint = call.tasks.code_fingerprint(call.file)?;
        TaskDoc::at(call.file).put(FAILED_HASH_KEY, &fingerprint)?;
        return Ok(Step::Stop(tests_stop(call)?));
    }
    if name == PERSIST && child.stderr.contains(SENSITIVE_REFUSAL) {
        let stop = call.stop(StopKind::User, SENSITIVE_REASON, SENSITIVE_NEXT);
        return Ok(Step::Stop(stop));
    }
    Ok(Step::Ran)
}

/// O motivo vem só do estado, para a mesma falha sair igual em toda chamada.
fn tests_stop(call: &Call) -> Result<Stop> {
    let config = call.tasks.harness.config_file("tasks.yml");
    let max = config_get(&config, "max_attempts")?;
    let reason = TESTS_REASON
        .replace("{attempts}", &call.state("attempts"))
        .replace("{max}", &max);
    Ok(call.stop(StopKind::Agent, &reason, TESTS_NEXT))
}

fn evidence_ids(call: &Call, status: &str) -> Result<String> {
    let list = call.tasks.evidence_review_list(call.file)?;
    let ids: Vec<String> = list
        .iter()
        .enumerate()
        .filter(|(_, item)| item.status == status)
        .map(|(position, _)| format!("EV-{:02}", position + 1))
        .collect();
    Ok(ids.join(", "))
}

/// `next` com a versão que o aceite do chat exige sob o aval.
fn with_version(call: &Call, next: &str) -> Result<String> {
    let version = call.tasks.version_hint(call.file, call.spec)?;
    Ok(next.replace("{version}", &version))
}

/// Parada dos casos que só o usuário testa ou desbloqueia; `None` sem nenhum.
fn case_stop(call: &Call, only_user: &[Waiting]) -> Result<Option<Stop>> {
    let cases = stop_text(only_user);
    if cases.is_empty() {
        return Ok(None);
    }
    let to_test = only_user.iter().filter(|case| case.waits != Waits::Review);
    let ids: Vec<&str> = to_test.map(|case| case.id.as_str()).collect();
    let next = with_version(call, TEST_NEXT)?.replace("{ids}", &ids.join(", "));
    let reason = TEST_REASON.replace("{cases}", &cases);
    Ok(Some(call.stop(StopKind::User, &reason, &next)))
}

/// Saída do caso manual recusado que não volta sozinho para teste.
fn rejected_case_hint(call: &Call) -> Result<&'static str> {
    let manual = call.tasks.manual_kind();
    let states = call.tasks.evidence_review_list(call.file)?;
    let is_case = |item: &ReviewState| item.status == REJECTED_STATUS && item.kind == manual;
    Ok(if states.iter().any(is_case) {
        REJECTED_CASE
    } else {
        ""
    })
}

fn evidence_stop(call: &Call, problem: &Problem, ran: &[&'static str]) -> Result<Stop> {
    let with_ids = |kind, reason: &str, next: &str, ids: &str| {
        call.stop(
            kind,
            &reason.replace("{ids}", ids),
            &next.replace("{ids}", ids),
        )
    };
    let rejected = evidence_ids(call, REJECTED_STATUS)?;
    if !rejected.is_empty() {
        let next = format!("{REJECTED_NEXT}{}", rejected_case_hint(call)?);
        return Ok(with_ids(StopKind::Agent, REJECTED_REASON, &next, &rejected));
    }
    let only_user = manual_pending::only_user(call.tasks, call.file)?;
    let cases = case_stop(call, &only_user)?;
    let mut to_review = evidence_ids(call, TO_REVIEW_STATUS)?;
    match review::user_stop(call.tasks, call.file)? {
        Some(UserStop::Review { reason, ids }) => {
            let next = with_version(call, USER_REVIEW_NEXT)?;
            return Ok(with_ids(StopKind::User, &reason, &next, &ids));
        }
        Some(UserStop::Cases) if cases.is_some() => to_review.clear(),
        _ => {}
    }
    if !to_review.is_empty() {
        let is_case = only_user.iter().any(|case| case.waits == Waits::Review);
        if evidence_review(&call.tasks.harness) == COORDINATOR && !is_case {
            let (reason, next) = (COORDINATOR_REASON, COORDINATOR_NEXT);
            return Ok(with_ids(StopKind::Agent, reason, next, &to_review));
        }
        let (reason, next) = (USER_REVIEW_REASON, with_version(call, USER_REVIEW_NEXT)?);
        return Ok(with_ids(StopKind::User, reason, &next, &to_review));
    }
    Ok(cases.unwrap_or_else(|| generic(call, problem, ran)))
}

/// Parada pelo impedimento como o `finish` o descreve; só o usuário decide arquivo fora de
/// "Mudar" e achado da revisão sem decisão.
fn generic(call: &Call, problem: &Problem, ran: &[&'static str]) -> Stop {
    let (name, detail, next) = problem;
    let first_line = detail.lines().next().unwrap_or_default();
    let reason = format!("{name}: {first_line}");
    let next = if *name == PERSIST && ran.contains(&PERSIST) {
        call.fill(GUIDE_NEXT)
    } else {
        format!("{next}; {}", call.fill(AGAIN))
    };
    let for_user = *name == FILES || (*name == DIFF_REVIEW && next.starts_with(DECIDE));
    let kind = if for_user {
        StopKind::User
    } else {
        StopKind::Agent
    };
    Stop { kind, reason, next }
}

fn numbers(pending: &[&PendingCriterion], separator: &str) -> String {
    let list: Vec<String> = pending.iter().map(|item| item.number.to_string()).collect();
    list.join(separator)
}

fn unlinked(pending: &[PendingCriterion]) -> Vec<&PendingCriterion> {
    pending.iter().filter(|item| !item.linked).collect()
}

pub(super) fn criteria_stop(call: &Call, problem: &Problem, marking: &Marking) -> Stop {
    if marking.pending.is_empty() {
        return generic(call, problem, &[]);
    }
    let reason = CRITERIA_REASON.replace("{count}", &marking.pending.len().to_string());
    let without_proof = unlinked(&marking.pending);
    let next = if without_proof.is_empty() {
        CRITERIA_FIX_NEXT.to_string()
    } else {
        CRITERIA_NEXT
            .replace("{ids}", &numbers(&without_proof, ", "))
            .replace("{args}", &numbers(&without_proof, " "))
    };
    call.stop(StopKind::Agent, &reason, &next)
}

/// Parada pela revisão do código, com o mesmo motivo do fechamento da onda.
pub(super) fn code_stop(call: &Call, pending: &Pending) -> Stop {
    let kind = if pending.is_for_user() {
        StopKind::User
    } else {
        StopKind::Agent
    };
    let reason = format!("revisão do código: {}", pending.reason);
    call.stop(kind, &reason, &format!("{}; {{again}}", pending.next))
}

/// Persona `before_done` que cobre a diff e ainda não tem rodada gravada.
pub(super) fn before_done_stop(call: &Call) -> Result<Option<Stop>> {
    if !is_task_folder(call.file) {
        return Ok(None);
    }
    let harness = &call.tasks.harness;
    let paths = change_paths_of(harness, call.spec, call.task)?;
    let reviewed: Vec<String> = diff_reviews(call.file)?
        .into_iter()
        .map(|review| review.persona)
        .collect();
    let persona = other_reviewers(harness, call.file)?
        .into_iter()
        .find(|reviewer| {
            reviewer.momento == BEFORE_DONE
                && !matching(&reviewer.quando, &paths).is_empty()
                && !reviewed.contains(&reviewer.name)
        });
    Ok(persona.map(|reviewer| {
        let name = reviewer.name.as_str();
        call.stop(
            StopKind::Agent,
            &BEFORE_DONE_REASON.replace("{persona}", name),
            &BEFORE_DONE_NEXT.replace("{persona}", name),
        )
    }))
}

pub(super) fn criteria_lines(call: &Call, pending: &[PendingCriterion]) -> Vec<String> {
    if pending.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![call.fill(CRITERIA_HEADER)];
    lines.extend(
        pending
            .iter()
            .map(|item| format!("- {}: {}", item.number, item.reason)),
    );
    let without_proof = unlinked(pending);
    if !without_proof.is_empty() {
        let hint = MARK_HINT.replace("{args}", &numbers(&without_proof, " "));
        lines.push(call.fill(&hint));
    }
    lines
}

#[cfg(test)]
#[path = "advance_steps_tests.rs"]
mod tests;
