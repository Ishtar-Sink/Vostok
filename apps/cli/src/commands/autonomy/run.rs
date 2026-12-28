//! `vostok conduct run`: executa os portões mecânicos do aval até precisar do agente, do usuário ou
//! chegar ao destino (SPEC-112).

use anyhow::Result;

use super::conduct::{conduct_step, gate_spec, gate_view, Gate, GateView};
use super::level::{Standing, Step};
use super::run_gates::{self, Context, Mechanical};
use super::run_lock::RunLock;
use super::run_out::{End, Finish, GateRun, Held, Report};
use super::run_stops::{aval_stop, members_of, running, running_stop, stopped};
use super::run_tail::{self, Tail};
use super::{run_commit, scope, store};
use crate::commands::cycle::outcome::StopKind;
use crate::commands::session::switch_notice::{self, Switch};
use crate::commands::spec::Specs;
use crate::commands::task::Tasks;
use crate::harness::Harness;

const REPEATED: &str = "o portão se repetiu sem mudança de estado";
const WAITING: &str = "à espera do usuário";

pub(super) fn run(harness: &Harness, id: &str, json: bool) -> Result<()> {
    let mut done = GateRun::default();
    let (finish, switch) =
        conduct(harness, id, &mut done).unwrap_or_else(|error| (Finish::failed(id, &error), None));
    let finish = with_waiting(finish, &done.held);
    let report = Report {
        steps: done.steps,
        tasks: done.tasks,
        notices: done.notices,
        finish,
        switch,
    };
    report.emit(json)
}

/// O portão executado, com o estado de antes dele; igual na volta seguinte, nada mudou (RF-12).
#[derive(PartialEq, Eq)]
struct Dealt {
    next: String,
    reason: String,
    statuses: Vec<(String, String)>,
}

/// O que a chamada já fez vai para `done`, para o relatório sair mesmo com erro no meio.
fn conduct(harness: &Harness, id: &str, done: &mut GateRun) -> Result<(Finish, Option<Switch>)> {
    let target = scope::resolve(harness, id)?;
    let _lock = RunLock::acquire(harness)?;
    let tasks = Tasks::new(harness.clone())?;
    let since = store::load(harness, &target)?.map(|record| record.data);
    let context = Context {
        harness,
        tasks: &tasks,
        target: &target,
        since: since.as_deref().unwrap_or_default(),
    };
    let mut last = None;
    let finish = loop {
        if let Some(finish) = turn(&context, &mut last, done)? {
            break finish;
        }
    };
    let switch = match finish.end {
        End::Failed => None,
        end => switch_notice::reached(harness, &target, end == End::Reached),
    };
    Ok((finish, switch))
}

/// Uma volta: confere o aval de novo (RN-06), calcula o portão e o executa ou para.
fn turn(context: &Context, last: &mut Option<Dealt>, done: &mut GateRun) -> Result<Option<Finish>> {
    match run_tail::pending(context)? {
        Some(Tail::Commit(batch)) => {
            return Ok(absorb(done, run_commit::approve_commit(context, &batch)?));
        }
        Some(Tail::Halt(finish)) => return Ok(Some(finish)),
        None => {}
    }
    let standing = scope::effective_standing(context.harness, context.target)?;
    let (next, reason) = match conduct_step(context.harness, context.target)? {
        Step::Gate { next, reason } => (next, reason),
        Step::Stop(reason) => return halted(context, &standing, reason, last.is_some(), done),
    };
    if is_held(&next, last.as_ref(), &done.held) {
        return Ok(Some(held_stop(context, &done.held)));
    }
    let spec = gate_spec(context.target, &next);
    let members = members_of(context, &spec)?;
    let dealt = Dealt {
        statuses: members
            .iter()
            .map(|task| (task.id.clone(), task.status.clone()))
            .collect(),
        next,
        reason,
    };
    let for_agent = |reason: String| Finish {
        end: End::Stop(StopKind::Agent),
        reason,
        next: dealt.next.clone(),
    };
    if last.as_ref() == Some(&dealt) {
        return Ok(Some(for_agent(format!("{REPEATED}: {}", dealt.reason))));
    }
    if let Some(finish) = braked(context, &spec, &dealt, done) {
        return Ok(Some(finish));
    }
    let Some(gate) = run_gates::parse(&dealt.next) else {
        return Ok(Some(for_agent(dealt.reason.clone())));
    };
    if let Some(task) = running(context, &spec, &members, false)? {
        return Ok(Some(running_stop(context, &spec, task)));
    }
    *last = Some(dealt);
    Ok(absorb(done, run_gates::execute(context, &gate)?))
}

/// Sem portão: a parada guardada do usuário vem antes; com o aval perdido, o motivo dele vai junto.
fn halted(
    context: &Context,
    standing: &Standing,
    reason: String,
    started: bool,
    done: &GateRun,
) -> Result<Option<Finish>> {
    let active = *standing == Standing::Active;
    if !done.held.is_empty() {
        let mut finish = held_stop(context, &done.held);
        if !active {
            finish.reason.push_str(&format!("; {reason}"));
        }
        return Ok(Some(finish));
    }
    if active {
        return stopped(context, reason, started).map(Some);
    }
    aval_stop(context, standing, reason, started).map(Some)
}

/// O portão volta à tarefa que já espera o usuário, ou é o mesmo que acabou de rodar.
fn is_held(next: &str, last: Option<&Dealt>, held: &[Held]) -> bool {
    if held.is_empty() {
        return false;
    }
    let waits = match run_gates::parse(next) {
        Some(Mechanical::FinishTask { spec, id }) => {
            held.iter().any(|item| item.spec == spec && item.id == id)
        }
        _ => false,
    };
    waits || last.is_some_and(|last| last.next == next)
}

fn held_stop(context: &Context, held: &[Held]) -> Finish {
    let joined = |part: fn(&Held) -> &str| held.iter().map(part).collect::<Vec<_>>().join("; ");
    Finish {
        end: End::Stop(StopKind::User),
        reason: joined(|item| &item.reason),
        next: context.then_again(&joined(|item| &item.next)),
    }
}

/// Parada de outro motivo cita também o que espera o usuário, sem repetir.
fn with_waiting(mut finish: Finish, held: &[Held]) -> Finish {
    let missing: Vec<&str> = held
        .iter()
        .map(|item| item.reason.as_str())
        .filter(|reason| !finish.reason.contains(reason))
        .collect();
    if !missing.is_empty() {
        let missing = missing.join("; ");
        finish.reason.push_str(&format!("; {WAITING}: {missing}"));
    }
    finish
}

/// Junta o resultado do portão ao da chamada; `tarefas` fica com a última finalização.
fn absorb(done: &mut GateRun, gate: GateRun) -> Option<Finish> {
    done.steps.extend(gate.steps);
    done.notices.extend(gate.notices);
    if !gate.tasks.is_empty() {
        done.tasks = gate.tasks;
    }
    for item in gate.held {
        done.held
            .retain(|old| (&old.spec, &old.id) != (&item.spec, &item.id));
        done.held.push(item);
    }
    gate.finish
}

/// Conta as voltas do portão e guarda o aviso; com o freio ativo, a decisão é do usuário (CB-04).
fn braked(context: &Context, spec: &str, dealt: &Dealt, done: &mut GateRun) -> Option<Finish> {
    let specs = Specs {
        harness: context.harness.clone(),
    };
    let gate = Gate {
        spec_id: spec,
        since: context.since,
        next: &dealt.next,
        reason: &dealt.reason,
    };
    match gate_view(&specs, &gate) {
        GateView::Open(block) => {
            done.notices.push(block);
            None
        }
        GateView::Braked { reason, block, .. } => {
            done.notices.push(block);
            Some(Finish {
                end: End::Stop(StopKind::User),
                reason,
                next: format!("parar-e-perguntar {spec}"),
            })
        }
    }
}
