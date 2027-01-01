//! Tipos comuns aos níveis do aval e o despacho por nível (tarefa, história, spec e projeto).

use anyhow::{bail, Result};

use super::{level_project, level_spec, level_story, level_task};

use super::record::Target;
use crate::harness::Harness;

/// Situação do aval de um item; só `Active` deixa a condução seguir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Active,
    Missing,
    Revoked,
    Ended(String),
    RuleChanged,
    LimitReached,
}

impl Standing {
    pub fn reason(&self, id: &str) -> String {
        match self {
            Standing::Active => format!("o aval de {id} está ativo"),
            Standing::Missing => format!("{id} não está sob o aval"),
            Standing::Revoked => format!("o aval de {id} foi revogado"),
            Standing::Ended(reason) => format!("o aval de {id} terminou: {reason}"),
            Standing::RuleChanged => format!("a regra de confiança mudou desde o aval de {id}"),
            Standing::LimitReached => format!("o aval de {id} chegou ao limite de decisões"),
        }
    }
}

/// Próximo passo da condução: o portão a dar ou a parada com o motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Gate { next: String, reason: String },
    Stop(String),
}

/// Destinos aceitos no `--ate`, o sugerido e o alternativo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destinations {
    pub accepted: Vec<String>,
    pub suggested: String,
    pub alternative: Option<String>,
}

pub fn current_status(harness: &Harness, target: &Target) -> Result<String> {
    match target {
        Target::Task { spec, task } => level_task::current_status(harness, spec, task),
        Target::Story { spec, story } => level_story::current_status(harness, spec, story),
        Target::Spec(id) => level_spec::current_status(harness, id),
        Target::Project(id) => level_project::current_status(harness, id),
    }
}

pub fn destinations(harness: &Harness, target: &Target) -> Result<Destinations> {
    match target {
        Target::Task { spec, task } => level_task::destinations(harness, spec, task),
        Target::Story { spec, story } => level_story::destinations(harness, spec, story),
        Target::Spec(id) => level_spec::destinations(harness, id),
        Target::Project(id) => level_project::destinations(harness, id),
    }
}

pub fn check_ate(harness: &Harness, target: &Target, ate: &str) -> Result<()> {
    let accepted = destinations(harness, target)?.accepted;
    if accepted.iter().any(|name| name == ate) {
        return Ok(());
    }
    bail!(
        "o --ate {ate} não é destino de {} {}; use um de: {}",
        target.level().as_str(),
        target.id(),
        accepted.join(", ")
    )
}

pub fn planned_gates(harness: &Harness, target: &Target, ate: &str) -> Result<Vec<String>> {
    match target {
        Target::Task { spec, task } => level_task::planned_gates(harness, spec, task, ate),
        Target::Story { spec, story } => level_story::planned_gates(harness, spec, story),
        Target::Spec(id) => level_spec::planned_gates(harness, id, ate),
        Target::Project(id) => level_project::planned_gates(harness, id, ate),
    }
}

pub fn standing(harness: &Harness, target: &Target) -> Result<Standing> {
    match target {
        Target::Task { spec, task } => level_task::standing(harness, spec, task),
        Target::Story { spec, story } => level_story::standing(harness, spec, story),
        Target::Spec(id) => level_spec::standing(harness, id),
        Target::Project(id) => level_project::standing(harness, id),
    }
}

/// Falha fechada: aval ilegível ou erro de leitura para a condução, nunca a libera.
pub fn next(harness: &Harness, target: &Target) -> Step {
    let step = match target {
        Target::Task { spec, task } => level_task::next(harness, spec, task),
        Target::Story { spec, story } => level_story::next(harness, spec, story),
        Target::Spec(id) => level_spec::next(harness, id),
        Target::Project(id) => level_project::next(harness, id),
    };
    step.unwrap_or_else(|error| {
        Step::Stop(format!("não foi possível ler {}: {error:#}", target.id()))
    })
}
