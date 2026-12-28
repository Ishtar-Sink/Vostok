//! Aval de spec: status, destinos e portões, delegando ao próximo portão de hoje (SPEC-103, RF-10).

use anyhow::{anyhow, bail, Result};

use super::level::{Destinations, Standing, Step};
use crate::commands::spec::{self, AutonomyState, Specs};
use crate::harness::Harness;

/// Portões de cada status do ciclo da spec, na posição do status que os dá.
const SPEC_GATES: [&[&str]; 5] = [
    &["refine-spec"],
    &["approve-spec"],
    &["plan-tasks", "approve-plan"],
    &["execute-task", "finish-task", "approve-commit"],
    &["finalize-spec"],
];

pub(crate) fn cycle(harness: &Harness) -> Result<Vec<String>> {
    spec::lifecycle(&Specs {
        harness: harness.clone(),
    })
}

pub fn current_status(harness: &Harness, spec_id: &str) -> Result<String> {
    Ok(spec::autonomy_state(harness, spec_id)?.2)
}

pub fn standing(harness: &Harness, spec_id: &str) -> Result<Standing> {
    let (state, _, status) = spec::autonomy_state(harness, spec_id)?;
    Ok(match state {
        AutonomyState::Active => Standing::Active,
        AutonomyState::Missing => Standing::Missing,
        AutonomyState::Revoked => Standing::Revoked,
        AutonomyState::Ended => Standing::Ended(format!("a {spec_id} chegou a {status}")),
        AutonomyState::RuleChanged => Standing::RuleChanged,
        AutonomyState::LimitReached => Standing::LimitReached,
    })
}

impl From<spec::Step> for Step {
    fn from(step: spec::Step) -> Self {
        match step {
            spec::Step::Gate { next, reason } => Step::Gate { next, reason },
            spec::Step::Stop(reason) => Step::Stop(reason),
        }
    }
}

pub fn next(harness: &Harness, spec_id: &str) -> Result<Step> {
    let specs = Specs {
        harness: harness.clone(),
    };
    Ok(spec::next_gate(&specs, spec_id)?.into())
}

pub(super) fn position(cycle: &[String], status: &str, what: &str) -> Result<usize> {
    cycle
        .iter()
        .position(|name| name == status)
        .ok_or_else(|| anyhow!("{what} está em {status}, fora do ciclo da spec"))
}

/// O status já chegou ao `ate` ou passou dele.
pub(crate) fn reached(cycle: &[String], status: &str, ate: &str) -> Result<bool> {
    Ok(position(cycle, status, "a spec")? >= position(cycle, ate, "o ate")?)
}

pub fn destinations(harness: &Harness, spec_id: &str) -> Result<Destinations> {
    let cycle = cycle(harness)?;
    let status = current_status(harness, spec_id)?;
    let current = position(&cycle, &status, &format!("a {spec_id}"))?;
    let ahead = cycle.get(current + 1..cycle.len() - 1).unwrap_or_default();
    let Some(last) = ahead.last() else {
        bail!("a {spec_id} está em {status}; não há destino à frente");
    };
    Ok(Destinations {
        accepted: ahead.to_vec(),
        suggested: last.clone(),
        alternative: None,
    })
}

/// Portões dos status do atual até o anterior ao `ate`.
pub(super) fn gates_between(cycle: &[String], status: &str, ate: &str) -> Result<Vec<String>> {
    let from = position(cycle, status, "a spec")?;
    let until = position(cycle, ate, "o ate")?;
    Ok(SPEC_GATES
        .iter()
        .take(until)
        .skip(from)
        .flat_map(|gates| gates.iter().map(|gate| gate.to_string()))
        .collect())
}

pub fn planned_gates(harness: &Harness, spec_id: &str, ate: &str) -> Result<Vec<String>> {
    let status = current_status(harness, spec_id)?;
    gates_between(&cycle(harness)?, &status, ate)
}
