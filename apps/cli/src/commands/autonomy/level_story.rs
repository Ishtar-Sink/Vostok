//! Aval de história: o que ele cobre, quando termina e o próximo passo dele (SPEC-115, RF-26 e CT-19).

use std::path::Path;

use anyhow::{anyhow, bail, Result};

use super::conduct::recorded_end;
use super::level::{Destinations, Standing, Step};
use super::record::Target;
use super::{level_task, scope, store};
use crate::commands::oracle::reopen_avals::REACHED_TEXT;
use crate::commands::spec::{self, spec_tasks, Specs};
use crate::commands::spec_ready;
use crate::commands::story::state::{Board, Member, Standing as Story, State};
use crate::commands::story::store as story_store;
use crate::commands::story::turn::{Acceptance, Turn};
use crate::commands::task::{TaskDoc, Tasks};
use crate::commands::task_detail;
use crate::harness::Harness;

const ADJUST_GATE: &str = "adjust-task";
const APPROVE_GATE: &str = "approve-task";
const EXECUTE_GATE: &str = "execute-task";
const COMMIT_GATE: &str = "approve-commit";
const CLOSING_GATES: [&str; 2] = ["finish-task", COMMIT_GATE];
const WAVE_WORD: &str = "onda";

fn target_of(spec: &str, story: &str) -> Target {
    Target::Story {
        spec: spec.to_string(),
        story: story.to_string(),
    }
}

fn read(tasks: &Tasks, spec: &str, story: &str) -> Result<Story> {
    let board = Board::read(tasks, spec)?;
    let mut stories = board.into_iter().flat_map(|board| board.stories);
    stories
        .find(|found| found.record.id == story)
        .ok_or_else(|| anyhow!("a história {story} da {spec} não foi encontrada"))
}

fn read_with(harness: &Harness, spec: &str, story: &str) -> Result<Story> {
    read(&Tasks::new(harness.clone())?, spec, story)
}

pub fn current_status(harness: &Harness, spec: &str, story: &str) -> Result<String> {
    Ok(read_with(harness, spec, story)?.state.as_str().to_string())
}

/// O único destino é a conclusão das tarefas: aceitar é sempre do usuário.
pub fn destinations(harness: &Harness, spec: &str, story: &str) -> Result<Destinations> {
    let tasks = Tasks::new(harness.clone())?;
    let found = read(&tasks, spec, story)?;
    if found.members.iter().all(|member| member.closed) {
        let state = found.state.label();
        bail!("a {story} está {state}; não há destino à frente");
    }
    let done = tasks.status.done;
    Ok(Destinations {
        accepted: vec![done.clone()],
        suggested: done,
        alternative: None,
    })
}

pub fn planned_gates(harness: &Harness, spec: &str, story: &str) -> Result<Vec<String>> {
    let tasks = Tasks::new(harness.clone())?;
    let names = &tasks.status;
    let members = read(&tasks, spec, story)?.members;
    let is_any = |matches: &dyn Fn(&Member) -> bool| members.iter().any(matches);
    let mut gates = Vec::new();
    if is_any(&|member| task_detail::is_to_detail(&member.folder, &names.pending)) {
        gates.push(ADJUST_GATE);
    }
    if is_any(&|member| member.status == names.pending) {
        gates.push(APPROVE_GATE);
    }
    let to_execute = [&names.queued, &names.in_progress, &names.blocked];
    if is_any(&|member| member.parked || to_execute.contains(&&member.status)) {
        gates.push(EXECUTE_GATE);
    }
    gates.extend(CLOSING_GATES);
    Ok(gates.into_iter().map(str::to_string).collect())
}

/// Tarefas da história que terminaram com arquivo sem commit.
fn uncommitted(harness: &Harness, spec: &str, found: &Story) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for member in found.members.iter().filter(|member| !member.cancelled) {
        if !level_task::pending_commit(harness, spec, &member.id)?.is_empty() {
            ids.push(member.id.clone());
        }
    }
    Ok(ids)
}

/// Motivo de o aval ter terminado, ou `None` se ele segue.
fn ended(harness: &Harness, spec: &str, found: &Story) -> Result<Option<String>> {
    let id = &found.record.id;
    if found.state == State::Cancelled {
        return Ok(Some(format!("a {id} foi cancelada")));
    }
    let is_open = found.members.iter().any(|member| !member.closed);
    if is_open || !uncommitted(harness, spec, found)?.is_empty() {
        return Ok(None);
    }
    let done = Tasks::new(harness.clone())?.status.done;
    Ok(Some(format!("a {id}{REACHED_TEXT}{done}")))
}

pub fn standing(harness: &Harness, spec: &str, story: &str) -> Result<Standing> {
    let Some(record) = store::load(harness, &target_of(spec, story))? else {
        return Ok(Standing::Missing);
    };
    if record.is_revoked() {
        return Ok(Standing::Revoked);
    }
    if let Some(reason) = ended(harness, spec, &read_with(harness, spec, story)?)? {
        return Ok(Standing::Ended(reason));
    }
    level_task::standing_of(harness, spec, &record)
}

/// O aval terminou com as tarefas concluídas, e não por cancelamento nem por revogação. A tarefa que
/// entra na história depois disso pede outro aval.
pub(super) fn arrived(harness: &Harness, spec: &str, story: &str) -> Result<bool> {
    let members = read_with(harness, spec, story)?.members;
    if members.iter().any(|member| !member.closed) {
        return Ok(false);
    }
    let reason = match standing(harness, spec, story)? {
        Standing::Ended(reason) => Some(reason),
        _ => recorded_end(store::load(harness, &target_of(spec, story))?.as_ref()),
    };
    Ok(reason.is_some_and(|reason| reason.contains(REACHED_TEXT)))
}

/// O aceite que falta quando o aval terminou com a história pronta; aceitar é sempre do usuário.
pub(super) fn acceptance(harness: &Harness, spec: &str, story: &str) -> Result<Option<Acceptance>> {
    if !arrived(harness, spec, story)? || read_with(harness, spec, story)?.state != State::Ready {
        return Ok(None);
    }
    Ok(Some(Acceptance {
        reason: format!("aguardando o aceite de {spec}/{story}"),
        next: format!("vostok story show {spec} {story}"),
    }))
}

/// O próximo passo da spec, aceito só quando é da história; fora da vez, o motivo de ela não andar.
pub fn next(harness: &Harness, spec: &str, story: &str) -> Result<Step> {
    let state = standing(harness, spec, story)?;
    if state != Standing::Active {
        return Ok(Step::Stop(state.reason(&target_of(spec, story).id())));
    }
    let found = read_with(harness, spec, story)?;
    if found.members.iter().all(|member| member.closed) {
        return commit_step(harness, spec, &found);
    }
    let specs = Specs {
        harness: harness.clone(),
    };
    let reason = match Step::from(spec_ready::next_or(&specs, spec, spec::task_gate)?) {
        Step::Gate { next, reason } if is_inside(harness, spec, &found, &next)? => {
            return Ok(Step::Gate { next, reason });
        }
        Step::Gate { next, .. } => {
            format!("o próximo passo da {spec} é de fora da {story}: {next}")
        }
        Step::Stop(reason) => reason,
    };
    let turn = Turn::load(harness, spec)?;
    let mut held = found.members.iter().filter(|member| !member.closed);
    let held = held.find(|member| !turn.takes(&member.id));
    let outside = held.and_then(|member| {
        let reason = turn.outside(&member.id)?;
        Some(format!("a {} não começa agora: {reason}", member.id))
    });
    Ok(Step::Stop(outside.unwrap_or(reason)))
}

/// Todos os itens do portão são da história. O portão cita tarefas ou a onda inteira.
fn is_inside(harness: &Harness, spec: &str, found: &Story, next: &str) -> Result<bool> {
    let is_member = |id: &str| found.members.iter().any(|member| member.id == id);
    let words: Vec<&str> = next.split_whitespace().skip(1).collect();
    Ok(match words.as_slice() {
        [owner, ..] if *owner != spec => false,
        [_, WAVE_WORD, number] => {
            let wave = number.parse::<usize>().ok();
            let gates = spec_tasks(harness, spec)?;
            let mut of_wave = gates.iter().filter(|gate| Some(gate.wave) == wave);
            of_wave.all(|gate| is_member(&gate.id))
        }
        [_, ids @ ..] => !ids.is_empty() && ids.iter().all(|id| is_member(id)),
        [] => false,
    })
}

/// As tarefas terminaram e a vez já é de outra história, mas ainda há arquivo delas sem commit.
fn commit_step(harness: &Harness, spec: &str, found: &Story) -> Result<Step> {
    let pending = uncommitted(harness, spec, found)?;
    let gates = spec_tasks(harness, spec)?;
    let waves = gates.iter().filter(|gate| pending.contains(&gate.id));
    let Some(wave) = waves.map(|gate| gate.wave).min() else {
        let id = &found.record.id;
        return Ok(Step::Stop(format!("a {id} não tem mais o que commitar")));
    };
    Ok(Step::Gate {
        next: format!("{COMMIT_GATE} {spec} {WAVE_WORD} {wave}"),
        reason: format!(
            "a {} terminou com arquivos sem commit de {}",
            found.record.id,
            pending.join(", ")
        ),
    })
}

/// IDs das tarefas da história.
pub fn members(harness: &Harness, spec: &str, story: &str) -> Result<Vec<String>> {
    let found = read_with(harness, spec, story)?;
    Ok(found.members.into_iter().map(|member| member.id).collect())
}

/// A história da tarefa; `None` na avulsa e na que está fora de história.
pub fn of_task(harness: &Harness, spec: &str, task: &str) -> Option<Target> {
    let file = level_task::task_path(harness, spec, task).ok()?;
    of_file(spec, &file)
}

fn of_file(spec: &str, file: &Path) -> Option<Target> {
    let story = TaskDoc::at(file).get("story").ok()?;
    let story = story.trim();
    (!story.is_empty()).then(|| target_of(spec, story))
}

/// As histórias da spec, em ordem de ID, sem ler o conteúdo delas.
pub fn targets(harness: &Harness, spec: &str) -> Vec<Target> {
    let ids = harness
        .path("tasks")
        .and_then(|tasks| story_store::ids(&tasks.join(spec)))
        .unwrap_or_default();
    ids.iter().map(|id| target_of(spec, id)).collect()
}

/// Tarefas cobertas por aval de história ativo. Sem aval gravado, o quadro nem é lido.
pub(super) fn covered_tasks(harness: &Harness, spec: &str) -> Result<Vec<String>> {
    let mut covered = Vec::new();
    for target in targets(harness, spec) {
        if store::load(harness, &target)?.is_none()
            || scope::effective_standing(harness, &target)? != Standing::Active
        {
            continue;
        }
        if let Target::Story { story, .. } = &target {
            covered.extend(members(harness, spec, story)?);
        }
    }
    Ok(covered)
}
