//! `vostok task advance`: roda as etapas que faltam na finalização da tarefa e para na primeira
//! que precisa do agente ou do usuário (SPEC-111, TASK-05).

use std::cell::RefCell;
use std::path::Path;

use anyhow::{bail, Result};
use clap::Parser;
use serde_json::json;

use super::advance_steps::{
    before_done_stop, code_stop, criteria_lines, criteria_stop, step, vostok, Call, Problem, Step,
    Stop, CRITERIA,
};
use super::next;
use super::outcome::{Exit, Outcome, StopKind, TaskResult};
use super::proof::{mark_proven, Marking, PendingCriterion};
use crate::commands::review_code;
use crate::commands::subtask::gate;
use crate::commands::task::{rejected_of, status_of, TaskDoc, Tasks};
use crate::commands::task_detail::is_to_detail;
use crate::harness::Harness;

pub(crate) const RESULT_IDLE: &str = "fora da finalização";
pub(super) const RESULT_STOPPED: &str = "parou";
pub(crate) const RESULT_DONE: &str = "concluída";
const IDLE_REASON: &str = "a {task} está {status}: {why}";
const TO_DETAIL: (&str, &str) = ("a detalhar", "detalhar {task} pela skill adjust-task");
const TO_APPROVE: (&str, &str) = (
    "aguarda a aprovação do usuário",
    "pedir ao usuário a aprovação da {task} (vostok task approve approve {spec} {task})",
);
const TO_START: (&str, &str) = (
    "aguarda o pedido de execução do usuário",
    "pedir ao usuário a execução da {task} (vostok task start {spec} {task})",
);
const IN_QUEUE: (&str, &str) = ("aguarda a vez na fila", next::QUEUED);
const RUNNING: (&str, &str) = ("a execução ainda não terminou", next::STARTED);
const BLOCKED: (&str, &str) = (
    "espera a decisão do usuário",
    "mostrar as falhas ao usuário e, com a decisão dele, vostok task resume {spec} {task} \"<decisão do usuário>\"",
);

/// Modo da chamada: `relay` repassa a saída das etapas (desligado no `--json`).
pub(crate) struct Run {
    pub relay: bool,
    pub pedido: Option<String>,
    /// Blocos de voltas e de espaço de build que os comandos filhos imprimiram.
    pub blocks: RefCell<Vec<String>>,
}

/// Resultado do avanço de uma tarefa, com os critérios que seguem abertos (RF-16).
pub(crate) struct Advanced {
    pub task: TaskResult,
    pub next: String,
    pub criteria: Vec<PendingCriterion>,
    /// Aviso da revisão do código que não rodou por falta de diff.
    pub notice: Option<String>,
}

/// Avança uma tarefa até a conclusão ou até a primeira parada.
pub(crate) fn advance(tasks: &Tasks, spec: &str, task: &str, run: &Run) -> Result<Advanced> {
    let file = tasks.find_task(spec, task)?;
    advance_call(&Call {
        tasks,
        spec,
        task,
        file: &file,
        run,
    })
}

fn advance_call(call: &Call) -> Result<Advanced> {
    if finalizing(call.tasks, call.file) {
        finalize(call)
    } else {
        idle(call)
    }
}

/// Executada ou em validação, ou em execução com a evidência recusada pelo usuário (CT-14).
pub(crate) fn finalizing(tasks: &Tasks, file: &Path) -> bool {
    let status = &tasks.status;
    let current = status_of(file);
    if [
        &status.executed,
        &status.validating,
        &status.awaiting_review,
    ]
    .contains(&&current)
    {
        return true;
    }
    let evidence = TaskDoc::at(file).get("evidence_result").unwrap_or_default();
    current == status.in_progress && evidence == "failed" && !rejected_of(file).is_empty()
}

fn idle_texts(
    call: &Call,
    current: &str,
) -> Result<Option<(StopKind, (&'static str, &'static str))>> {
    let status = &call.tasks.status;
    if is_to_detail(call.file, &status.pending) {
        return Ok(Some((StopKind::Agent, TO_DETAIL)));
    }
    let texts = match current {
        _ if current == status.pending => (StopKind::User, TO_APPROVE),
        _ if current == status.approved => (StopKind::User, TO_START),
        _ if current == status.queued => (StopKind::User, IN_QUEUE),
        _ if current == status.in_progress => (StopKind::Agent, RUNNING),
        _ if current == status.blocked => (StopKind::User, BLOCKED),
        _ if status.closed(current) => return Ok(None),
        _ => bail!(
            "a {} está com status '{current}', que o task advance não conhece; nada foi feito",
            call.task
        ),
    };
    Ok(Some(texts))
}

/// A próxima subtarefa da tarefa em execução; com todas feitas ou sem lista, vale o texto comum.
fn subtask_stop(call: &Call, current: &str) -> Result<Option<Stop>> {
    if current != call.tasks.status.in_progress {
        return Ok(None);
    }
    let found = gate::problem(call.tasks, call.file, (call.spec, call.task))?;
    Ok(found.map(|(name, detail, next)| Stop {
        kind: StopKind::Agent,
        reason: idle_reason(call, current, &format!("{name}: {detail}")),
        next,
    }))
}

fn idle_reason(call: &Call, current: &str, why: &str) -> String {
    let text = IDLE_REASON.replace("{status}", current);
    call.fill(&text.replace("{why}", why))
}

/// Parada de uma tarefa fora da finalização; `None` na tarefa fechada.
fn idle_stop(call: &Call, current: &str) -> Result<Option<Stop>> {
    if let Some(stop) = subtask_stop(call, current)? {
        return Ok(Some(stop));
    }
    Ok(idle_texts(call, current)?.map(|(kind, (why, next))| Stop {
        kind,
        reason: idle_reason(call, current, why),
        next: call.fill(next),
    }))
}

/// Fora da finalização nada é gravado: só o próximo passo (RF-03).
fn idle(call: &Call) -> Result<Advanced> {
    let stop = idle_stop(call, &status_of(call.file))?;
    Ok(advanced(call, RESULT_IDLE, stop, Vec::new()))
}

fn advanced(
    call: &Call,
    result: &str,
    stop: Option<Stop>,
    criteria: Vec<PendingCriterion>,
) -> Advanced {
    let next = match &stop {
        Some(stop) => stop.next.clone(),
        None => call.fill(next::finished(call.task)),
    };
    let task = TaskResult {
        id: call.task.to_string(),
        status: status_of(call.file),
        result: result.to_string(),
        reason: stop.as_ref().map(|stop| stop.reason.clone()),
        stop: stop.as_ref().map(|stop| stop.kind),
    };
    Advanced {
        task,
        next,
        criteria,
        notice: None,
    }
}

/// Marca os critérios com prova uma vez, mesmo quando a parada é de outra etapa (CT-14).
fn mark_once(call: &Call, problems: &[Problem], marking: &mut Option<Marking>) -> Result<()> {
    if marking.is_none() && problems.iter().any(|problem| problem.0 == CRITERIA) {
        *marking = Some(mark_proven(&call.tasks.harness, call.spec, call.task)?);
    }
    Ok(())
}

/// Cada etapa roda no máximo uma vez por chamada e os critérios são marcados uma vez: o laço acaba.
fn first_stop(call: &Call, marking: &mut Option<Marking>) -> Result<Option<Stop>> {
    let mut ran: Vec<&'static str> = Vec::new();
    loop {
        let current = status_of(call.file);
        if current == call.tasks.status.blocked {
            return idle_stop(call, &current);
        }
        let problems = call
            .tasks
            .finish_problems(call.spec, call.task, call.file)?;
        let Some(first) = problems.first() else {
            return Ok(None);
        };
        if first.0 == CRITERIA {
            if let Some(done) = marking {
                return Ok(Some(criteria_stop(call, first, done)));
            }
            mark_once(call, &problems, marking)?;
            continue;
        }
        if let Step::Stop(stop) = step(call, first, &mut ran)? {
            mark_once(call, &problems, marking)?;
            return Ok(Some(stop));
        }
    }
}

fn finalize(call: &Call) -> Result<Advanced> {
    let harness = &call.tasks.harness;
    let notice = review_code::notice(harness, call.spec, call.task)?;
    if let Some(pending) = review_code::pending(harness, call.spec, call.task)? {
        let stop = Some(code_stop(call, &pending));
        return Ok(advanced(call, RESULT_STOPPED, stop, Vec::new()));
    }
    let result = run_steps(call)?;
    Ok(Advanced { notice, ..result })
}

fn run_steps(call: &Call) -> Result<Advanced> {
    let mut marking = None;
    let mut stop = first_stop(call, &mut marking)?;
    if stop.is_none() {
        stop = before_done_stop(call)?;
    }
    let criteria = marking.map(|marking| marking.pending).unwrap_or_default();
    if stop.is_some() {
        return Ok(advanced(call, RESULT_STOPPED, stop, criteria));
    }
    finish(call)?;
    Ok(advanced(call, RESULT_DONE, None, criteria))
}

fn finish(call: &Call) -> Result<()> {
    let mut args = vec!["task", "finish", call.spec, call.task];
    if let Some(pedido) = &call.run.pedido {
        args.extend(["--pedido", pedido.as_str()]);
    }
    let child = vostok(call, &args)?;
    if child.code() != 0 {
        bail!(
            "a conclusão de {} pelo vostok task finish falhou (código {}); nada mais foi feito",
            call.task,
            child.code()
        );
    }
    Ok(())
}

/// O `--pedido` é global no `Cli`; o processo daqui recebe os mesmos argumentos da chamada.
pub(crate) fn pedido_of_process() -> Option<String> {
    crate::cli::Cli::try_parse_from(crate::commands::quick::task_ref::expanded_args().ok()?)
        .ok()?
        .pedido
}

pub(super) fn run(spec: &str, task: &str, json: bool) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let run = Run {
        relay: !json,
        pedido: pedido_of_process(),
        blocks: RefCell::default(),
    };
    let advanced = advance(&tasks, spec, task, &run)?;
    let file = tasks.find_task(spec, task)?;
    let call = Call {
        tasks: &tasks,
        spec,
        task,
        file: &file,
        run: &run,
    };
    emit(&call, &advanced, json)
}

fn outcome_of(advanced: &Advanced) -> Outcome {
    let outcome = Outcome::new(advanced.next.clone()).with_tasks(vec![advanced.task.clone()]);
    match (advanced.task.stop, &advanced.task.reason) {
        (Some(kind), Some(reason)) => outcome.stopped(kind, reason.clone()),
        _ => outcome,
    }
}

fn emit(call: &Call, advanced: &Advanced, json: bool) -> Result<()> {
    let outcome = outcome_of(advanced);
    if !json {
        if let Some(notice) = &advanced.notice {
            println!("{notice}");
        }
        for line in criteria_lines(call, &advanced.criteria) {
            println!("{line}");
        }
        return outcome.finish(false);
    }
    let mut value = outcome.json();
    let criteria: Vec<serde_json::Value> = advanced
        .criteria
        .iter()
        .map(|item| json!({"numero": item.number, "ligado": item.linked, "motivo": item.reason}))
        .collect();
    value["criterios"] = json!(criteria);
    if let Some(notice) = &advanced.notice {
        value["avisos"] = json!([notice]);
    }
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}
