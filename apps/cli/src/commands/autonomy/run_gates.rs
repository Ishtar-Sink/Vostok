//! Portões que o `vostok conduct run` executa sozinho: aprovar e finalizar tarefas (SPEC-112, RF-02 e RF-03).

use std::cell::RefCell;
use std::path::PathBuf;

use anyhow::Result;

use super::record::Target;
use super::run_commit;
use super::run_out::{stops_of, End, Finish, GateRun, Passed, Stopped};
use super::run_record::{record, Decision};
use crate::commands::cycle::advance::{self, Advanced, Run, RESULT_DONE};
use crate::commands::cycle::commit_plan::Selection;
use crate::commands::cycle::outcome::{StopKind, TaskResult};
use crate::commands::cycle::wave_advance::{advance_all, finalizing_ids, wave_of};
use crate::commands::quick::task_ref::{is_quick_id, joined};
use crate::commands::spec::spec_tasks;
use crate::commands::task::{status_of, Tasks};
use crate::commands::task_holds::has_open_closers;
use crate::harness::Harness;

const APPROVE_GATE: &str = "approve-task";
const FINISH_GATE: &str = "finish-task";
const RESULT_ERROR: &str = "erro";
pub(super) const ERROR_PREFIX: &str = "Erro: ";

/// O alvo e a data do aval, para todos os portões.
pub(super) struct Context<'a> {
    pub harness: &'a Harness,
    pub tasks: &'a Tasks,
    pub target: &'a Target,
    pub since: &'a str,
}

impl Context<'_> {
    /// O passo pedido, seguido da retomada pelo próprio comando.
    pub(super) fn then_again(&self, step: &str) -> String {
        format!("{step}; depois, vostok conduct run {}", self.target.id())
    }

    pub(super) fn stop(&self, kind: StopKind, reason: String, step: &str) -> Finish {
        Finish {
            end: End::Stop(kind),
            reason,
            next: self.then_again(step),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mechanical {
    ApproveTask { spec: String, ids: Vec<String> },
    FinishTask { spec: String, id: String },
    ApproveCommit { spec: String, selection: Selection },
}

/// `None` é portão do agente; na avulsa, o ID único vale como spec e tarefa.
pub(super) fn parse(next: &str) -> Option<Mechanical> {
    let mut words = next.split_whitespace().map(str::to_string);
    let (gate, spec) = (words.next()?, words.next()?);
    let mut ids: Vec<String> = words.collect();
    if gate == run_commit::COMMIT_GATE {
        let selection = run_commit::selection_of(&spec, &ids)?;
        return Some(Mechanical::ApproveCommit { spec, selection });
    }
    if ids.is_empty() && is_quick_id(&spec) {
        ids.push(spec.clone());
    }
    match (gate.as_str(), ids.as_slice()) {
        (_, []) => None,
        (APPROVE_GATE, _) => Some(Mechanical::ApproveTask { spec, ids }),
        (FINISH_GATE, [id]) => Some(Mechanical::FinishTask {
            id: id.clone(),
            spec,
        }),
        _ => None,
    }
}

pub(super) fn execute(context: &Context, gate: &Mechanical) -> Result<GateRun> {
    match gate {
        Mechanical::ApproveTask { spec, ids } => approve(context, spec, ids),
        Mechanical::FinishTask { spec, id } => finalize(context, spec, id),
        Mechanical::ApproveCommit { spec, selection } => {
            let batch = run_commit::Batch::of(spec, selection.clone());
            run_commit::approve_commit(context, &batch)
        }
    }
}

/// O item como o usuário o cita: na avulsa sai só o ID.
fn suffix(spec: &str, detail: &str) -> String {
    if is_quick_id(spec) {
        String::new()
    } else {
        format!(" ({spec}{detail})")
    }
}

pub(super) fn refused(context: &Context, error: &anyhow::Error) -> GateRun {
    let step = "mostrar a recusa ao usuário e pedir a decisão dele";
    GateRun::ended(context.stop(StopKind::User, format!("{error:#}"), step))
}

fn approve(context: &Context, spec: &str, ids: &[String]) -> Result<GateRun> {
    let items = joined(spec, &ids.join(" "), " ");
    let files: Vec<PathBuf> = ids
        .iter()
        .map(|id| context.tasks.find_task(spec, id))
        .collect::<Result<_>>()?;
    let exceptions = context.tasks.timeout_exceptions(&files)?;
    if !exceptions.is_empty() {
        return Ok(GateRun::ended(long_timeout(context, &items, &exceptions)));
    }
    if let Some(message) = refusal_of(context, "validate", &items)? {
        let step = format!("adjust-task {items}");
        let finish = context.stop(StopKind::Agent, message, &step);
        return Ok(GateRun::ended(finish));
    }
    let decision = Decision {
        spec,
        gate: APPROVE_GATE,
        title: "Aprovação".to_string(),
        ids,
    };
    if let Err(error) = record(context, &decision) {
        return Ok(refused(context, &error));
    }
    if let Some(message) = refusal_of(context, "approve", &items)? {
        return Ok(GateRun::ended(Finish {
            end: End::Failed,
            reason: message,
            next: context.then_again("resolver o erro da aprovação"),
        }));
    }
    let listed = ids.join(", ");
    Ok(GateRun {
        steps: vec![Passed {
            gate: APPROVE_GATE,
            target: target_text(context, spec),
            line: format!("Aprovadas: {listed}{}", suffix(spec, "")),
            result: listed,
        }],
        ..GateRun::default()
    })
}

/// O alvo do passo sem onda: a spec, ou o item no aval de tarefa e de avulsa.
pub(super) fn target_text(context: &Context, spec: &str) -> String {
    match context.target {
        Target::Task { .. } => context.target.id(),
        _ => spec.to_string(),
    }
}

fn long_timeout(context: &Context, items: &str, exceptions: &[String]) -> Finish {
    let listed: Vec<&str> = exceptions
        .iter()
        .map(|line| line.trim_start_matches("- "))
        .collect();
    let step = format!(
        "mostrar a exceção ao usuário e, com a resposta dele, vostok task approve approve {items}"
    );
    let reason = format!(
        "evidência com tempo-limite acima do padrão: {}",
        listed.join("; ")
    );
    context.stop(StopKind::User, reason, &step)
}

/// Roda o `task approve` no próprio binário; devolve a mensagem quando ele recusa.
fn refusal_of(context: &Context, action: &str, items: &str) -> Result<Option<String>> {
    let mut args = vec!["task", "approve", action];
    args.extend(items.split_whitespace());
    let output = run_commit::child(context, &args, None)?;
    if output.status.success() {
        return Ok(None);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr.trim();
    let message = message.strip_prefix(ERROR_PREFIX).unwrap_or(message);
    Ok(Some(message.to_string()))
}

/// As tarefas a finalizar; sem `wave`, só a do aval de tarefa ou de avulsa (CT-03).
struct Finalizing<'a> {
    spec: &'a str,
    wave: Option<u32>,
    ids: Vec<String>,
}

fn finalizing_of<'a>(context: &Context, spec: &'a str, id: &str) -> Result<Finalizing<'a>> {
    if matches!(context.target, Target::Task { .. }) {
        return Ok(Finalizing {
            spec,
            wave: None,
            ids: vec![id.to_string()],
        });
    }
    let wave = wave_of(context.tasks, spec, id)?;
    Ok(Finalizing {
        spec,
        wave: Some(wave),
        ids: finalizing_ids(context.harness, spec, wave),
    })
}

fn finalize(context: &Context, spec: &str, id: &str) -> Result<GateRun> {
    let batch = finalizing_of(context, spec, id)?;
    let title = match batch.wave {
        Some(wave) => format!("Finalização da onda {wave}"),
        None => "Finalização".to_string(),
    };
    let decision = Decision {
        spec,
        gate: FINISH_GATE,
        title,
        ids: &batch.ids,
    };
    if let Err(error) = record(context, &decision) {
        return Ok(refused(context, &error));
    }
    let run = Run {
        relay: false,
        pedido: None,
        blocks: RefCell::default(),
    };
    let advanced = match batch.wave {
        Some(wave) => advance_all(context.tasks, spec, wave, &run)?,
        None => vec![advance_alone(context, spec, id, &run)?],
    };
    let waiting = waiting_ids(context, &batch);
    let mut result = finished(context, &batch, advanced, waiting);
    result.notices.splice(0..0, run.blocks.into_inner());
    Ok(result)
}

/// O relatório da finalização; erro depois dela não apaga o que já foi concluído.
fn finished(
    context: &Context,
    batch: &Finalizing,
    advanced: Vec<Advanced>,
    waiting: Result<Vec<String>>,
) -> GateRun {
    let (finish, held) = match waiting.map(|ids| stops_of(batch.spec, &advanced, &ids)) {
        Ok(Stopped::Agent(mut finish)) => {
            finish.next = context.then_again(&finish.next);
            run_commit::add_missing_note(context, batch.spec, &batch.ids, &mut finish.reason);
            (Some(finish), Vec::new())
        }
        Ok(Stopped::User(held)) => (None, held),
        Err(error) => (
            Some(Finish::failed(&context.target.id(), &error)),
            Vec::new(),
        ),
    };
    GateRun {
        steps: finished_step(context, batch, &advanced),
        notices: advanced
            .iter()
            .filter_map(|item| item.notice.clone())
            .collect(),
        tasks: advanced.into_iter().map(|item| item.task).collect(),
        held,
        finish,
    }
}

/// O erro do avanço vira parada do agente, como na onda.
fn advance_alone(context: &Context, spec: &str, id: &str, run: &Run) -> Result<Advanced> {
    let error = match advance::advance(context.tasks, spec, id, run) {
        Ok(advanced) => return Ok(advanced),
        Err(error) => error,
    };
    Ok(Advanced {
        task: TaskResult {
            id: id.to_string(),
            status: status_of(&context.tasks.find_task(spec, id)?),
            result: RESULT_ERROR.to_string(),
            reason: Some(format!("{error:#}")),
            stop: Some(StopKind::Agent),
        },
        next: format!("resolver o erro de {id}"),
        criteria: Vec::new(),
        notice: None,
    })
}

/// Tarefas que só fecham depois de outra ainda aberta; o portão da spec também segue sem elas.
fn waiting_ids(context: &Context, batch: &Finalizing) -> Result<Vec<String>> {
    if batch.wave.is_none() {
        return Ok(Vec::new());
    }
    let all = spec_tasks(context.harness, batch.spec)?;
    Ok(all
        .iter()
        .filter(|task| has_open_closers(context.tasks, &all, task))
        .map(|task| task.id.clone())
        .collect())
}

fn finished_step(context: &Context, batch: &Finalizing, advanced: &[Advanced]) -> Vec<Passed> {
    let done: Vec<&str> = advanced
        .iter()
        .filter(|item| item.task.result == RESULT_DONE)
        .map(|item| item.task.id.as_str())
        .collect();
    if done.is_empty() {
        return Vec::new();
    }
    let (target, detail) = match batch.wave {
        Some(wave) => (
            format!("{} onda {wave}", batch.spec),
            format!(", onda {wave}"),
        ),
        None => (target_text(context, batch.spec), String::new()),
    };
    let listed = done.join(", ");
    vec![Passed {
        gate: FINISH_GATE,
        target,
        line: format!("Concluídas: {listed}{}", suffix(batch.spec, &detail)),
        result: listed,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_the_mechanical_gates() {
        let approve = |spec: &str, ids: &[&str]| {
            Some(Mechanical::ApproveTask {
                spec: spec.into(),
                ids: ids.iter().map(|id| id.to_string()).collect(),
            })
        };
        let finish = |spec: &str, id: &str| {
            Some(Mechanical::FinishTask {
                spec: spec.into(),
                id: id.into(),
            })
        };
        assert_eq!(
            parse("approve-task SPEC-001 TASK-01 TASK-02"),
            approve("SPEC-001", &["TASK-01", "TASK-02"])
        );
        assert_eq!(
            parse("finish-task SPEC-001 TASK-02"),
            finish("SPEC-001", "TASK-02")
        );
        assert_eq!(parse("approve-task QT-001"), approve("QT-001", &["QT-001"]));
        assert_eq!(parse("finish-task QT-001"), finish("QT-001", "QT-001"));
    }

    #[test]
    fn parse_leaves_the_others_to_the_agent() {
        for next in [
            "execute-task SPEC-001 onda 1",
            "adjust-task SPEC-001 TASK-01",
            "approve-task SPEC-001",
            "finish-task SPEC-001",
            "",
        ] {
            assert_eq!(parse(next), None, "{next}");
        }
    }

    /// RF-10: o que já foi concluído aparece mesmo quando a leitura seguinte falha.
    #[test]
    fn error_after_the_finish_keeps_the_steps_and_notices() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join("vostok");
        crate::embedded::extract_to(&root).unwrap();
        let harness = Harness { root };
        let context = Context {
            tasks: &Tasks::new(harness.clone()).unwrap(),
            harness: &harness,
            target: &Target::Spec("SPEC-001".into()),
            since: "",
        };
        let batch = Finalizing {
            spec: "SPEC-001",
            wave: Some(1),
            ids: vec!["TASK-01".into()],
        };
        let done = Advanced {
            task: TaskResult {
                id: "TASK-01".into(),
                status: "done".into(),
                result: RESULT_DONE.into(),
                reason: None,
                stop: None,
            },
            next: String::new(),
            criteria: Vec::new(),
            notice: Some("aviso".into()),
        };
        let waiting = Err(anyhow::anyhow!("pasta ilegível"));
        let run = finished(&context, &batch, vec![done], waiting);
        assert_eq!(run.steps[0].line, "Concluídas: TASK-01 (SPEC-001, onda 1)");
        assert_eq!(run.notices, ["aviso"]);
        let finish = run.finish.unwrap();
        assert_eq!(
            (finish.end, finish.reason.as_str()),
            (End::Failed, "pasta ilegível")
        );
    }
}
