//! Onde o `vostok conduct run` para: o aval que não está ativo e o estado das tarefas (SPEC-112, RF-05).

use anyhow::Result;

use super::conduct::recorded_end;
use super::level::{self, Standing};
use super::record::Target;
use super::run_gates::Context;
use super::run_out::{End, Finish};
use super::{accept_stop, level_project, level_spec, level_story, scope, store};
use crate::commands::cycle::advance;
use crate::commands::cycle::outcome::StopKind;
use crate::commands::manual_pending::{only_user, stop_text};
use crate::commands::oracle::review::waits_for_user;
use crate::commands::project;
use crate::commands::quick::task_ref::joined;
use crate::commands::spec::{self, spec_tasks, Specs, TaskGate};
use crate::commands::task_holds::pending_prints;
use crate::harness::Harness;

const REPORT_NEXT: &str =
    "responder ao usuário com o relatório das decisões e rodar vostok commit check";

/// Tarefas do item: a do aval de tarefa ou de avulsa, as da história ou todas as da spec.
pub(super) fn members_of(context: &Context, spec: &str) -> Result<Vec<TaskGate>> {
    let (spec, task) = match context.target {
        Target::Task { spec, task } => (spec, task),
        Target::Story { spec, story } => {
            let ids = level_story::members(context.harness, spec, story)?;
            let mut gates = spec_tasks(context.harness, spec)?;
            gates.retain(|gate| ids.contains(&gate.id));
            return Ok(gates);
        }
        _ => return spec_tasks(context.harness, spec),
    };
    Ok(vec![TaskGate {
        id: task.clone(),
        status: level::current_status(
            context.harness,
            &Target::Task {
                spec: spec.clone(),
                task: task.clone(),
            },
        )?,
        closes_after: Vec::new(),
        wave: 1,
    }])
}

/// Primeira tarefa em execução sem evidência recusada pelo usuário.
pub(super) fn running<'a>(
    context: &Context,
    spec: &str,
    members: &'a [TaskGate],
) -> Result<Option<&'a TaskGate>> {
    for task in members {
        if task.status != context.tasks.status.in_progress {
            continue;
        }
        let file = context.tasks.find_task(spec, &task.id)?;
        if !advance::finalizing(context.tasks, &file) {
            return Ok(Some(task));
        }
    }
    Ok(None)
}

fn is_task_aval(context: &Context) -> bool {
    matches!(context.target, Target::Task { .. })
}

fn halt(context: &Context, kind: StopKind, reason: String, step: &str) -> Finish {
    Finish {
        end: End::Stop(kind),
        reason,
        next: context.then_again(step),
    }
}

pub(super) fn running_stop(context: &Context, spec: &str, task: &TaskGate) -> Finish {
    let command = if is_task_aval(context) {
        format!("vostok task check {}", joined(spec, &task.id, " "))
    } else {
        format!("vostok task wave close {spec} {}", task.wave)
    };
    let reason = format!(
        "a {} está em {}; a execução ainda não terminou",
        task.id, task.status
    );
    let step = format!("ao terminar a execução, {command}");
    halt(context, StopKind::Agent, reason, &step)
}

/// Primeira spec filha abaixo do destino do projeto; `None` com todas no destino.
pub(super) fn open_child(
    harness: &Harness,
    target: &Target,
    project_id: &str,
) -> Result<Option<String>> {
    let Some(record) = store::load(harness, target)? else {
        return Ok(None);
    };
    let proposed = project::project_proposed(harness, project_id)?;
    let open = level_project::open_children(harness, &proposed, &record.ate)?;
    Ok(open.into_iter().next())
}

/// Parada com o aval ativo, classificada pelo estado do item e não pelo texto.
pub(super) fn stopped(context: &Context, reason: String, started: bool) -> Result<Finish> {
    let spec = match context.target {
        Target::Spec(id) | Target::Story { spec: id, .. } | Target::Task { spec: id, .. } => {
            id.clone()
        }
        Target::Project(id) => {
            let Some(child) = open_child(context.harness, context.target, id)? else {
                return Ok(reached(reason));
            };
            let target = Target::Spec(child.clone());
            let standing = scope::effective_standing(context.harness, &target)?;
            if standing != Standing::Active {
                let end = match inactive_end(context, &target, &standing, started)? {
                    // A filha chegou ao próprio destino, mas ainda está abaixo do destino do projeto.
                    End::Reached => lost(started),
                    end => end,
                };
                return inactive(context, &target, end, reason);
            }
            child
        }
    };
    let members = members_of(context, &spec)?;
    if let Some(task) = running(context, &spec, &members)? {
        return Ok(running_stop(context, &spec, task));
    }
    waiting_stop(context, &spec, &members, reason)
}

/// Paradas sem execução em curso: a fila é do agente, e o resto é do usuário.
fn waiting_stop(
    context: &Context,
    spec: &str,
    members: &[TaskGate],
    reason: String,
) -> Result<Finish> {
    let known = &context.tasks.status;
    let with = |status: &String| members.iter().find(|task| &task.status == status);
    if let Some(task) = with(&known.queued) {
        let step = format!("vostok task begin {}", joined(spec, &task.id, " "));
        let reason = format!("a {} está em {}, na fila", task.id, task.status);
        return Ok(halt(context, StopKind::Agent, reason, &step));
    }
    if let Some(task) = with(&known.blocked) {
        let step = format!(
            "mostrar as falhas ao usuário e, com a decisão dele, vostok task resume {} \"<decisão do usuário>\"",
            joined(spec, &task.id, " ")
        );
        let reason = format!("a {} está bloqueada; a decisão é do usuário", task.id);
        return Ok(halt(context, StopKind::User, reason, &step));
    }
    if let Some(stop) = review_stop(context, spec, members)? {
        return Ok(stop);
    }
    if let Some(accept) = accept_stop::of(context) {
        return Ok(halt(context, StopKind::User, accept.reason, &accept.next));
    }
    let step = "mostrar o motivo ao usuário";
    Ok(halt(context, StopKind::User, reason, step))
}

/// Conferência do usuário: cita as evidências que faltam e o comando que grava a resposta. `None` sem
/// tarefa à espera dele.
fn review_stop(context: &Context, spec: &str, members: &[TaskGate]) -> Result<Option<Finish>> {
    let mut listed = Vec::new();
    let mut commands = Vec::new();
    for task in members {
        let file = context.tasks.find_task(spec, &task.id)?;
        if !waits_for_user(context.tasks, &file)? {
            continue;
        }
        let prints = pending_prints(context.harness, spec, &task.id)?;
        listed.push(match prints.is_empty() {
            true => task.id.clone(),
            false => format!("{} ({})", task.id, prints.join(", ")),
        });
        let item = joined(spec, &task.id, " ");
        let version = context.tasks.version_hint(&file, spec)?;
        let cases = stop_text(&only_user(context.tasks, &file)?);
        if !cases.is_empty() {
            commands.push(format!(
                "pedir o teste com vostok task manual {item} ({cases})"
            ));
        }
        commands.push(format!(
            "vostok task evidence {item} --reviewed <EV-NN>{version}"
        ));
    }
    if listed.is_empty() {
        return Ok(None);
    }
    let reason = format!("aguardando conferência do usuário: {}", listed.join(", "));
    let step = format!(
        "mostrar as evidências ao usuário e, com a resposta dele, {}",
        commands.join("; ")
    );
    Ok(Some(halt(context, StopKind::User, reason, &step)))
}

fn reached(reason: String) -> Finish {
    Finish {
        end: End::Reached,
        reason,
        next: REPORT_NEXT.to_string(),
    }
}

/// Sem aval no começo é recusa; perdido no meio da chamada, a decisão é do usuário (CB-01, CB-02).
fn lost(started: bool) -> End {
    if started {
        End::Stop(StopKind::User)
    } else {
        End::Failed
    }
}

/// O item cujo aval caiu: o próprio, ou o pai quando só o dele deixou de valer.
fn fallen(harness: &Harness, target: &Target) -> Result<Target> {
    if level::standing(harness, target)? != Standing::Active {
        return Ok(target.clone());
    }
    match store::load(harness, target)?.and_then(|record| record.pai) {
        Some(parent) => fallen(harness, &scope::resolve(harness, &parent)?),
        None => Ok(target.clone()),
    }
}

/// O novo aval é pedido para o item que o perdeu; a retomada segue com o alvo da chamada.
fn inactive(context: &Context, target: &Target, end: End, reason: String) -> Result<Finish> {
    if end == End::Reached {
        return Ok(reached(reason));
    }
    let step = format!(
        "pedir a decisão ao usuário (novo aval: vostok conduct propose {})",
        fallen(context.harness, target)?.id()
    );
    Ok(Finish {
        end,
        reason,
        next: context.then_again(&step),
    })
}

/// O aval do alvo terminou no destino; ativo ou perdido antes dele, não.
pub(super) fn reached_destination(context: &Context, target: &Target) -> Result<bool> {
    let standing = scope::effective_standing(context.harness, target)?;
    if standing == Standing::Active {
        return Ok(false);
    }
    Ok(inactive_end(context, target, &standing, false)? == End::Reached)
}

/// Parada pelo aval do alvo que não está ativo.
pub(super) fn aval_stop(
    context: &Context,
    standing: &Standing,
    reason: String,
    started: bool,
) -> Result<Finish> {
    let end = inactive_end(context, context.target, standing, started)?;
    if let (End::Reached, Some(accept)) = (&end, accept_stop::of(context)) {
        return Ok(halt(context, StopKind::User, accept.reason, &accept.next));
    }
    inactive(context, context.target, end, reason)
}

fn inactive_end(
    context: &Context,
    target: &Target,
    standing: &Standing,
    started: bool,
) -> Result<End> {
    let record = store::load(context.harness, target)?;
    let ended = match standing {
        Standing::LimitReached => return Ok(End::Stop(StopKind::User)),
        Standing::Ended(_) => true,
        _ => recorded_end(record.as_ref()).is_some(),
    };
    let ate = record.map(|record| record.ate).unwrap_or_default();
    // Status fora do ciclo (cancelada, promovida) não chega ao destino.
    if ended && at_destination(context, target, &ate).unwrap_or(false) {
        return Ok(End::Reached);
    }
    Ok(lost(started))
}

fn at_destination(context: &Context, target: &Target, ate: &str) -> Result<bool> {
    let harness = context.harness;
    match target {
        Target::Task { .. } => {
            let ahead = level::destinations(harness, target)?.accepted;
            Ok(!ahead.iter().any(|name| name == ate))
        }
        Target::Story { spec, story } => level_story::arrived(harness, spec, story),
        Target::Spec(_) => {
            let cycle = spec::lifecycle(&Specs {
                harness: harness.clone(),
            })?;
            let status = level::current_status(harness, target)?;
            level_spec::reached(&cycle, &status, ate)
        }
        Target::Project(id) => Ok(open_child(harness, context.target, id)?.is_none()),
    }
}
