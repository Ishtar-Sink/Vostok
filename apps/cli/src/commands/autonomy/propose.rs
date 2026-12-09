//! Proposta do aval: os candidatos em ordem fixa, o plano e a versão do plano (SPEC-103, RF-01 a RF-03).

use std::collections::BTreeSet;

use anyhow::Result;

use super::record::Target;
use super::{level, scope};
use crate::commands::project;
use crate::commands::spec::{self, Specs};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get, sha256_hex};

const VERSION_LENGTH: usize = 12;
const IN_PROGRESS_KEYS: [&str; 4] = ["in_progress", "executed", "validating", "awaiting_review"];
const OPEN_SPEC_KEYS: [&str; 3] = ["refined", "approved", "planned"];
const CLEAR_STATUS: &str = "clear";
const NONE: &str = "nenhum";

/// O que o aval cobre: o item, de onde parte, até onde vai, os portões e o aval pai.
pub struct Plan {
    pub target: Target,
    pub desde: String,
    pub ate: String,
    pub alternative: Option<String>,
    pub gates: Vec<String>,
    pub pai: Option<(String, String)>,
}

/// Plano do item; sem `ate`, o destino sugerido do nível.
pub fn plan(harness: &Harness, target: &Target, ate: Option<&str>) -> Result<Plan> {
    let destinations = level::destinations(harness, target)?;
    let ate = match ate {
        Some(ate) => {
            level::check_ate(harness, target, ate)?;
            ate.to_string()
        }
        None => destinations.suggested.clone(),
    };
    Ok(Plan {
        target: target.clone(),
        desde: level::current_status(harness, target)?,
        gates: level::planned_gates(harness, target, &ate)?,
        pai: scope::parent(harness, target)?.map(|parent| (parent.target.id(), parent.ate)),
        alternative: destinations.alternative,
        ate,
    })
}

/// As seis linhas do plano, na ordem do contrato.
pub fn lines(plan: &Plan) -> Vec<String> {
    let alternative = plan
        .alternative
        .as_ref()
        .filter(|alternative| **alternative != plan.ate)
        .map(|alternative| format!(" (alternativa: {alternative})"))
        .unwrap_or_default();
    let gates = if plan.gates.is_empty() {
        NONE.to_string()
    } else {
        plan.gates.join(", ")
    };
    let parent = plan
        .pai
        .as_ref()
        .map_or(NONE.to_string(), |(id, ate)| format!("{id} (até {ate})"));
    vec![
        format!("- Nível: {}", plan.target.level().as_str()),
        format!("- ID: {}", plan.target.id()),
        format!("- Desde: {}", plan.desde),
        format!("- Até: {}{alternative}", plan.ate),
        format!("- Portões: {gates}"),
        format!("- Pai: {parent}"),
    ]
}

/// Versão do plano: o hash das linhas impressas.
pub fn version(plan: &Plan) -> String {
    sha256_hex(lines(plan).join("\n").as_bytes())[..VERSION_LENGTH].to_string()
}

/// Item que a proposta sem ID oferece, com o status de hoje e o destino sugerido.
pub struct Candidate {
    pub target: Target,
    pub status: String,
    pub ate: String,
}

fn candidate(harness: &Harness, target: Target) -> Result<Candidate> {
    Ok(Candidate {
        status: level::current_status(harness, &target)?,
        ate: level::destinations(harness, &target)?.suggested,
        target,
    })
}

fn task_status(harness: &Harness, key: &str) -> Result<String> {
    config_get(&harness.config_file("tasks.yml"), &format!("status.{key}"))
}

fn working_tasks(harness: &Harness) -> Result<Vec<Target>> {
    let working: Vec<String> = IN_PROGRESS_KEYS
        .iter()
        .map(|key| task_status(harness, key))
        .collect::<Result<_>>()?;
    let mut found = Vec::new();
    for spec_id in scope::specs_with_tasks(harness) {
        for name in scope::tasks_of(harness, &spec_id) {
            let target = Target::Task {
                spec: spec_id.clone(),
                task: name,
            };
            if working.contains(&level::current_status(harness, &target)?) {
                found.push(target);
            }
        }
    }
    Ok(found)
}

fn open_specs(harness: &Harness) -> Result<Vec<Target>> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let dir = specs.refined_dir()?;
    let open: Vec<String> = OPEN_SPEC_KEYS
        .iter()
        .map(|key| config_get(&harness.config_file("specs.yml"), &format!("status.{key}")))
        .collect::<Result<_>>()?;
    let mut ids = BTreeSet::new();
    for name in spec::markdown_files(&dir) {
        let file = dir.join(name);
        let status = frontmatter_get(&file, "status").unwrap_or_default();
        if let (true, Ok(id)) = (open.contains(&status), frontmatter_get(&file, "id")) {
            ids.insert(id);
        }
    }
    Ok(ids.into_iter().map(Target::Spec).collect())
}

fn clear_projects(harness: &Harness) -> Vec<Target> {
    project::project_ids(harness)
        .into_iter()
        .filter(|id| project::project_status(harness, id).as_deref() == Some(CLEAR_STATUS))
        .map(Target::Project)
        .collect()
}

/// Candidatos em ordem fixa: tarefas em andamento, specs com aval ativo, specs abertas sem aval e
/// projetos em clear; cada grupo por ID e cada item uma vez, no primeiro grupo que o tem.
pub fn candidates(harness: &Harness) -> Result<Vec<Candidate>> {
    let mut targets = working_tasks(harness)?;
    targets.extend(
        spec::active_autonomies(harness)
            .into_iter()
            .map(|(id, _, _)| Target::Spec(id)),
    );
    targets.extend(open_specs(harness)?);
    targets.extend(clear_projects(harness));
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for target in targets
        .into_iter()
        .filter(|target| seen.insert(target.id()))
    {
        found.push(candidate(harness, target)?);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_has_twelve_characters_and_follows_the_lines() {
        let plan = Plan {
            target: Target::Spec("SPEC-001".into()),
            desde: "refined".into(),
            ate: "implemented".into(),
            alternative: None,
            gates: vec!["approve-spec".into()],
            pai: None,
        };
        assert_eq!(
            lines(&plan),
            [
                "- Nível: spec",
                "- ID: SPEC-001",
                "- Desde: refined",
                "- Até: implemented",
                "- Portões: approve-spec",
                "- Pai: nenhum",
            ]
        );
        assert_eq!(version(&plan).len(), 12);
        assert_eq!(version(&plan), version(&plan));
    }
}
