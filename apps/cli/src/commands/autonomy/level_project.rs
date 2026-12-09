//! Aval de projeto: status, destinos e portões pela ordem das ondas das specs filhas (SPEC-103, RF-11).

use anyhow::{anyhow, bail, Result};

use super::level::{Destinations, Standing, Step};
use super::record::Target;
use super::{level_spec, rule, store};
use crate::commands::project::{self, ProjectAutonomyState, ProjectState, ProposedSpec};
use crate::commands::spec::{self, Specs};
use crate::harness::Harness;
use crate::support::config_get;

pub fn current_status(harness: &Harness, project_id: &str) -> Result<String> {
    Ok(ProjectState::load(harness, project_id)?.status)
}

pub fn standing(harness: &Harness, project_id: &str) -> Result<Standing> {
    let (state, _) = project::project_autonomy_state(harness, project_id)?;
    match state {
        ProjectAutonomyState::Missing => return Ok(Standing::Missing),
        ProjectAutonomyState::Revoked => return Ok(Standing::Revoked),
        ProjectAutonomyState::Ended(reason) => return Ok(Standing::Ended(reason)),
        ProjectAutonomyState::Active => {}
    }
    let record = store::load(harness, &Target::Project(project_id.into()))?;
    Ok(match record {
        Some(record) if !record.regra.is_empty() && !rule::matches(harness, &record.regra) => {
            Standing::RuleChanged
        }
        _ => Standing::Active,
    })
}

fn cancelled_status(harness: &Harness) -> Result<String> {
    config_get(&harness.config_file("specs.yml"), "status.cancelled")
        .map_err(|_| anyhow!("status.cancelled ausente em config/specs.yml"))
}

/// Specs filhas ainda abaixo do `ate`, na ordem das ondas e sem as canceladas.
pub(super) fn open_children(
    harness: &Harness,
    proposed: &[ProposedSpec],
    ate: &str,
) -> Result<Vec<String>> {
    let ordered = project::spec_waves(proposed).map_err(|cyclic| {
        anyhow!(
            "dependência circular entre as specs propostas: {}",
            cyclic.join(", ")
        )
    })?;
    let cycle = spec::lifecycle(&Specs {
        harness: harness.clone(),
    })?;
    let cancelled = cancelled_status(harness)?;
    let mut open = Vec::new();
    for item in ordered {
        let Some(child) = item.proposed.spec else {
            bail!("a proposta {} ainda não tem spec criada", item.proposed.id);
        };
        let status = level_spec::current_status(harness, &child)?;
        if status != cancelled && !level_spec::reached(&cycle, &status, ate)? {
            open.push(child);
        }
    }
    Ok(open)
}

fn ate_of(harness: &Harness, project_id: &str) -> Result<String> {
    store::load(harness, &Target::Project(project_id.into()))?
        .map(|record| record.ate)
        .ok_or_else(|| anyhow!("{project_id} não está sob o aval"))
}

pub fn next(harness: &Harness, project_id: &str) -> Result<Step> {
    let state = standing(harness, project_id)?;
    if state != Standing::Active {
        return Ok(Step::Stop(state.reason(project_id)));
    }
    let ate = ate_of(harness, project_id)?;
    let proposed = project::project_proposed(harness, project_id)?;
    match open_children(harness, &proposed, &ate)?.first() {
        Some(child) => level_spec::next(harness, child),
        None => Ok(Step::Stop(format!(
            "todas as specs filhas do {project_id} chegaram a {ate}"
        ))),
    }
}

pub fn destinations(harness: &Harness, _project_id: &str) -> Result<Destinations> {
    let cycle = spec::lifecycle(&Specs {
        harness: harness.clone(),
    })?;
    let accepted = cycle.get(1..cycle.len() - 1).unwrap_or_default().to_vec();
    let suggested = accepted
        .last()
        .cloned()
        .ok_or_else(|| anyhow!("o ciclo da spec não tem destinos"))?;
    Ok(Destinations {
        accepted,
        suggested,
        alternative: None,
    })
}

pub fn planned_gates(harness: &Harness, project_id: &str, ate: &str) -> Result<Vec<String>> {
    let cycle = spec::lifecycle(&Specs {
        harness: harness.clone(),
    })?;
    let proposed = project::project_proposed(harness, project_id)?;
    let mut gates = Vec::new();
    for child in open_children(harness, &proposed, ate)? {
        let status = level_spec::current_status(harness, &child)?;
        for gate in level_spec::gates_between(&cycle, &status, ate)? {
            gates.push(format!("{child}: {gate}"));
        }
    }
    Ok(gates)
}
