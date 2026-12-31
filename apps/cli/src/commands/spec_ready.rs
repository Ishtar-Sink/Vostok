//! Portão das tarefas do fluxo novo: a tarefa livre anda antes do preparo das outras e da
//! conferência dos prints, pedida numa parada só (SPEC-130, RF-24 a RF-28).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use super::cycle::advance::finalizing;
use super::cycle::commit_plan::{self, Selection};
use super::oracle::review;
use super::spec::{evidence_review, spec_tasks, Specs, Step, TaskGate};
use super::story::turn::Turn;
use super::task::Tasks;
use super::task_detail::autonomy::wave_gate;
use super::task_detail::{dependencies_of, is_to_detail, open_dependencies};
use super::task_flow::is_lean;
use super::task_holds::{file_hold, has_open_closers, pending_prints, Hold};
use crate::changes;
use crate::harness::Harness;

pub(crate) const COORDINATOR: &str = "coordenador";

/// O portão de hoje, usado quando não há nada a adiantar.
type Fallback = fn(&Specs, &str) -> Result<Step>;

struct Member {
    gate: TaskGate,
    lean: bool,
    to_detail: bool,
    dependencies: Vec<String>,
    /// Dependências fechadas.
    released: bool,
    /// Terminou, mas só fecha depois de outra.
    closing: bool,
    hold: Option<Hold>,
}

struct Scene<'a> {
    specs: &'a Specs,
    spec_id: &'a str,
    tasks: Tasks,
    members: Vec<Member>,
    /// Tarefas com evidência que só o usuário confere.
    on_user: BTreeSet<String>,
}

/// O próximo passo da spec; na falta de um, a correção de uma evidência recusada pelo usuário ou a
/// parada do aceite de história.
pub(crate) fn next_or(specs: &Specs, spec_id: &str, fallback: Fallback) -> Result<Step> {
    let step = planned_step(specs, spec_id, fallback)?;
    if matches!(step, Step::Gate { .. }) {
        return Ok(step);
    }
    if let Some(correction) = first_correction(&specs.harness, spec_id)? {
        return Ok(correction);
    }
    let accept = Turn::load(&specs.harness, spec_id)?.acceptance();
    Ok(accept.map_or(step, |accept| Step::Stop(accept.reason)))
}

fn first_correction(harness: &Harness, spec_id: &str) -> Result<Option<Step>> {
    let tasks = Tasks::new(harness.clone())?;
    let dir = tasks.tasks_root.join(spec_id);
    let mut gates = spec_tasks(harness, spec_id)?;
    gates.sort_by_key(|gate| gate.wave);
    let refused = gates.iter().find(|gate| {
        gate.status == tasks.status.in_progress && finalizing(&tasks, &dir.join(&gate.id))
    });
    Ok(refused.map(|gate| correction_gate(&format!("{spec_id} {}", gate.id), &gate.id)))
}

/// Portão da tarefa com evidência recusada: a correção é do agente. `ids` são os IDs como os
/// comandos os recebem.
pub(crate) fn correction_gate(ids: &str, task: &str) -> Step {
    Step::Gate {
        next: format!("execute-task {ids}"),
        reason: format!(
            "a {task} tem evidência recusada pelo usuário; corrija o que o motivo em conferencias.md aponta e gere de novo com vostok task evidence {ids} --antecipada"
        ),
    }
}

fn planned_step(specs: &Specs, spec_id: &str, fallback: Fallback) -> Result<Step> {
    let Some(scene) = Scene::read(specs, spec_id)? else {
        return fallback(specs, spec_id);
    };
    match scene.step()? {
        Some(step) => Ok(step),
        None => fallback(specs, spec_id),
    }
}

pub(crate) fn finish_gate(spec_id: &str, task: &str, validating: bool) -> Step {
    let reason = if validating {
        format!("a {task} está em validação; a finalização é retomada")
    } else {
        format!("a {task} foi executada")
    };
    Step::Gate {
        next: format!("finish-task {spec_id} {task}"),
        reason,
    }
}

/// A tarefa à espera de conferência que não depende do usuário.
pub(crate) fn awaiting_gate(harness: &Harness, spec_id: &str, task: &str) -> Step {
    let reason = if evidence_review(harness) == COORDINATOR {
        format!("a {task} aguarda a conferência das evidências, que é do coordenador")
    } else {
        format!("a {task} tem evidência a gerar de novo")
    };
    Step::Gate {
        next: format!("finish-task {spec_id} {task}"),
        reason,
    }
}

fn ids<'a>(members: impl Iterator<Item = &'a &'a Member>) -> Vec<String> {
    members.map(|member| member.gate.id.clone()).collect()
}

impl<'a> Scene<'a> {
    /// `None` quando o portão de hoje já dá a resposta certa.
    fn read(specs: &'a Specs, spec_id: &'a str) -> Result<Option<Self>> {
        let harness = &specs.harness;
        let tasks = Tasks::new(harness.clone())?;
        let gates = spec_tasks(harness, spec_id)?;
        let known = &tasks.status;
        let exists = |id: &String| gates.iter().any(|gate| &gate.id == id);
        let broken = gates.iter().any(|gate| {
            gate.status == known.blocked || gate.closes_after.iter().any(|id| !exists(id))
        });
        if broken {
            return Ok(None);
        }
        let dir = tasks.tasks_root.join(spec_id);
        let closing: Vec<bool> = gates
            .iter()
            .map(|gate| {
                [&known.executed, &known.validating].contains(&&gate.status)
                    && has_open_closers(&tasks, &gates, gate)
            })
            .collect();
        let on_user = review::on_user(harness, spec_id, &gates)?;
        let turn = Turn::load(harness, spec_id)?;
        let mut members = Vec::new();
        let gates = gates.into_iter().zip(closing);
        for (gate, closing) in gates.filter(|(gate, _)| turn.takes(&gate.id)) {
            let file = dir.join(&gate.id);
            let approved = gate.status == known.approved;
            members.push(Member {
                lean: !known.closed(&gate.status) && is_lean(&file)?,
                to_detail: is_to_detail(&file, &known.pending),
                dependencies: dependencies_of(&file),
                released: open_dependencies(&dir, &file, harness).is_empty(),
                closing,
                hold: match approved {
                    true => file_hold(harness, spec_id, &gate.id)?,
                    false => None,
                },
                gate,
            });
        }
        let scene = Scene {
            on_user,
            specs,
            spec_id,
            tasks,
            members,
        };
        Ok(scene.has_what_to_change().then_some(scene))
    }

    fn has_what_to_change(&self) -> bool {
        self.members.iter().any(|member| member.lean)
            && self.members.iter().any(|member| {
                (member.lean && member.to_detail && member.released)
                    || self.awaits_user(member)
                    || member.hold.is_some()
            })
    }

    fn awaits_user(&self, member: &Member) -> bool {
        self.on_user.contains(&member.gate.id)
    }

    /// Tarefas que só andam depois da conferência do usuário, com as que dependem delas em cadeia.
    fn stopped(&self) -> BTreeSet<&str> {
        let known = &self.tasks.status;
        let mut stopped: BTreeSet<&str> = BTreeSet::new();
        loop {
            let before = stopped.len();
            for member in &self.members {
                let status = &member.gate.status;
                let depends = [&known.pending, &known.approved].contains(&status)
                    && member
                        .dependencies
                        .iter()
                        .any(|id| stopped.contains(id.as_str()));
                let held = member.hold.as_ref().is_some_and(|hold| hold.awaiting);
                if self.awaits_user(member) || depends || held {
                    stopped.insert(&member.gate.id);
                }
            }
            if stopped.len() == before {
                return stopped;
            }
        }
    }

    fn step(&self) -> Result<Option<Step>> {
        let stopped = self.stopped();
        let mut waves: BTreeMap<usize, Vec<&Member>> = BTreeMap::new();
        for member in &self.members {
            waves.entry(member.gate.wave).or_default().push(member);
        }
        let mut passed = false;
        for (wave, members) in waves {
            let is_stopped = |member: &&Member| stopped.contains(member.gate.id.as_str());
            let free: Vec<&Member> = members
                .iter()
                .copied()
                .filter(|member| !self.tasks.status.closed(&member.gate.status))
                .filter(|member| !is_stopped(member) && !member.closing)
                .collect();
            if !free.is_empty() {
                return self.free_step(wave, &free, passed);
            }
            if members.iter().any(|member| member.closing) {
                return Ok(None);
            }
            if let Some(step) = self.commit_step(wave, &members)? {
                return Ok(Some(step));
            }
            passed |= members.iter().any(is_stopped);
        }
        if stopped.is_empty() {
            return Ok(None);
        }
        self.review_stop().map(Some)
    }

    /// O commit sai da mesma conta do `vostok task commit propose`, que já deixa de fora o que
    /// divide arquivo com a tarefa à espera do print.
    fn commit_step(&self, wave: usize, members: &[&Member]) -> Result<Option<Step>> {
        let done = &self.tasks.status.done;
        if !members.iter().any(|member| &member.gate.status == done)
            || changes::dirty_files(&self.specs.project_root()?).is_err()
        {
            return Ok(None);
        }
        let selection = Selection {
            tasks: Vec::new(),
            wave: Some(u32::try_from(wave)?),
        };
        let plan = commit_plan::plan(&self.specs.harness, self.spec_id, &selection)?;
        let files: BTreeSet<String> = plan
            .commits
            .into_iter()
            .flat_map(|commit| commit.files)
            .map(|file| file.path)
            .collect();
        if files.is_empty() {
            return Ok(None);
        }
        let files: Vec<String> = files.into_iter().collect();
        Ok(Some(Step::Gate {
            next: format!("approve-commit {} onda {wave}", self.spec_id),
            reason: format!(
                "a onda {wave} terminou com arquivos sem commit: {}",
                files.join(", ")
            ),
        }))
    }

    /// Passo da onda que ainda tem tarefa livre; `None` deixa a decisão com o portão de hoje.
    fn free_step(&self, wave: usize, free: &[&Member], passed: bool) -> Result<Option<Step>> {
        let known = &self.tasks.status;
        let finishing = free
            .iter()
            .find(|member| [&known.executed, &known.validating].contains(&&member.gate.status));
        if let Some(member) = finishing {
            let validating = member.gate.status == known.validating;
            let step = finish_gate(self.spec_id, &member.gate.id, validating);
            return Ok(Some(step));
        }
        let awaiting = free
            .iter()
            .find(|member| member.gate.status == known.awaiting_review);
        if let Some(member) = awaiting {
            let step = awaiting_gate(&self.specs.harness, self.spec_id, &member.gate.id);
            return Ok(Some(step));
        }
        let ready = |member: &&&Member| {
            member.lean
                && member.gate.status == known.approved
                && member.released
                && member.hold.is_none()
        };
        if free.iter().any(|member| ready(&member)) {
            return Ok(Some(Step::Gate {
                next: format!("execute-task {} onda {wave}", self.spec_id),
                reason: format!("a onda {wave} tem tarefas aprovadas para executar"),
            }));
        }
        for to_detail in [false, true] {
            let pending = ids(free.iter().filter(|member| {
                member.lean && member.gate.status == known.pending && member.to_detail == to_detail
            }));
            let gate = wave_gate(&self.specs.harness, self.spec_id, wave, &pending)?;
            if let Some((next, reason)) = gate {
                return Ok(Some(Step::Gate { next, reason }));
            }
        }
        Ok(self.waiting_stop(free, passed))
    }

    fn waiting_stop(&self, free: &[&Member], passed: bool) -> Option<Step> {
        let known = &self.tasks.status;
        let old_can_go = free.iter().any(|member| {
            !member.lean && [&known.approved, &known.pending].contains(&&member.gate.status)
        });
        let held = free
            .iter()
            .find_map(|member| member.hold.as_ref().map(|hold| (&member.gate.id, hold)));
        if let (Some((id, hold)), false) = (held, old_can_go) {
            return Some(Step::Stop(format!("a {id} {}", hold.reason())));
        }
        let first = free.first().filter(|member| {
            passed
                && member.lean
                && [&known.in_progress, &known.queued].contains(&&member.gate.status)
        })?;
        Some(Step::Stop(format!(
            "a {} está em {}; nada a avançar sozinho",
            first.gate.id, first.gate.status
        )))
    }

    fn review_stop(&self) -> Result<Step> {
        let mut listed = Vec::new();
        for member in self
            .members
            .iter()
            .filter(|member| self.awaits_user(member))
        {
            let id = &member.gate.id;
            let prints = pending_prints(&self.specs.harness, self.spec_id, id)?;
            listed.push(match prints.is_empty() {
                true => id.clone(),
                false => format!("{id} ({})", prints.join(", ")),
            });
        }
        Ok(Step::Stop(format!(
            "aguardando conferência do usuário: {}",
            listed.join(", ")
        )))
    }
}
