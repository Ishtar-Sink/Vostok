//! O aval dos quatro níveis: as conferências, a atenuação e a gravação atômica (SPEC-103, RF-04 e RF-16).

use anyhow::{anyhow, bail, Result};

use super::level::{self, Standing};
use super::record::{Record, Target};
use super::store::{self, Write};
use super::{propose, rule, scope};
use crate::commands::project::{self, ChildSpec, ProjectState};
use crate::commands::{child_autonomy, spec, task};
use crate::harness::Harness;
use crate::support::config_get;

const CLEAR: &str = "clear";

/// O que o usuário pediu: o destino, as palavras dele e a versão do plano que ele confirmou; sem a
/// versão, grava o plano calculado na hora (os atalhos `spec autonomy` e `project autonomy`).
pub struct GrantRequest {
    pub ate: String,
    pub motivo: String,
    pub versao: Option<String>,
}

/// O aval gravado, as specs filhas que o projeto cobriu e as puladas por terem aval próprio.
pub struct Granted {
    pub record: Record,
    pub children: Vec<String>,
    pub skipped: Vec<(String, String)>,
}

fn require_not_paused(state: &ProjectState) -> Result<()> {
    let Some(paused_at) = &state.paused_at else {
        return Ok(());
    };
    bail!(
        "o {} está pausado desde {}: {}; retome com vostok project resume {} antes de dar o aval",
        state.id,
        paused_at,
        state.paused_reason.as_deref().unwrap_or("-"),
        state.id
    )
}

fn require_clear(harness: &Harness, project_id: &str) -> Result<()> {
    project::reopen_if_changed(harness, project_id)?;
    let state = ProjectState::load(harness, project_id)?;
    require_not_paused(&state)?;
    if state.status == CLEAR {
        return Ok(());
    }
    let mut gaps = project::clear_gaps(harness, project_id)?;
    if gaps.is_empty() {
        gaps.push(format!("rode vostok project mark-clear {project_id}"));
    }
    bail!(
        "o {project_id} não está clear (status {}); falta para o clear:{}",
        state.status,
        project::gap_lines(&gaps)
    )
}

fn check_version(plan: &propose::Plan, asked: Option<&str>) -> Result<String> {
    let version = propose::version(plan);
    match asked {
        Some(asked) if asked != version => bail!(
            "a proposta mudou desde a versão {asked} (agora {version}); rode vostok conduct propose {} e confirme o plano novo",
            plan.target.id()
        ),
        _ => Ok(version),
    }
}

fn new_record(harness: &Harness, plan: &propose::Plan, request: &GrantRequest) -> Result<Record> {
    let version = check_version(plan, request.versao.as_deref())?;
    Ok(Record {
        target: plan.target.clone(),
        desde: plan.desde.clone(),
        ate: plan.ate.clone(),
        pai: plan.pai.as_ref().map(|(id, _)| id.clone()),
        plano: version,
        regra: rule::hash(harness),
        motivo: request.motivo.trim().to_string(),
        data: task::utc_now(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    })
}

fn grant_spec(harness: &Harness, record: Record) -> Result<()> {
    let id = record.target.id();
    spec::check_grant(harness, &id, &record.ate)?;
    let file = store::location(harness, &record.target)?;
    let draft = config_get(&harness.config_file("specs.yml"), "status.draft")?;
    child_autonomy::check_own_grant(harness, &id, &file, &draft)?;
    store::save(harness, Write::Grant(record))
}

fn child_record(harness: &Harness, child: &ChildSpec, project: &Record) -> Result<Record> {
    Ok(Record {
        target: Target::Spec(child.id.clone()),
        desde: level::current_status(harness, &Target::Spec(child.id.clone()))?,
        pai: Some(project.target.id()),
        extras: Vec::new(),
        ..project.clone()
    })
}

fn grant_project(harness: &Harness, mut record: Record) -> Result<Granted> {
    let project_id = record.target.id();
    let (kids, skipped) =
        child_autonomy::split_own(harness, project::children(harness, &project_id)?);
    for child in &kids {
        spec::check_grant(harness, &child.id, &record.ate).map_err(|error| {
            anyhow!(
                "aval do projeto recusado, nada foi gravado: {}: {error}",
                child.id
            )
        })?;
    }
    record.extras = vec![
        (
            "correlation_hash".to_string(),
            project::correlation_file_hash(harness, &project_id)?,
        ),
        (
            "children_hash".to_string(),
            project::children_hash(harness, &project_id)?,
        ),
    ];
    let mut writes = Vec::new();
    for child in &kids {
        writes.push(Write::Grant(child_record(harness, child, &record)?));
    }
    writes.push(Write::Grant(record.clone()));
    store::save_all(harness, &writes)?;
    let children = kids.into_iter().map(|child| child.id).collect();
    Ok(Granted {
        record,
        children,
        skipped,
    })
}

/// Dá o aval ao item: confere o motivo, o aval já ativo, a versão do plano e o aval pai, e grava.
pub fn grant(harness: &Harness, target: &Target, request: &GrantRequest) -> Result<Granted> {
    let id = target.id();
    if request.motivo.trim().is_empty() {
        bail!("o aval precisa das palavras do usuário em --motivo");
    }
    if level::standing(harness, target)? == Standing::Active {
        bail!("{id} já está sob o aval; revogue antes com vostok conduct revoke {id}");
    }
    if let Target::Project(project_id) = target {
        require_clear(harness, project_id)?;
    }
    let plan = propose::plan(harness, target, Some(&request.ate))?;
    let record = new_record(harness, &plan, request)?;
    if let Some(parent) = scope::parent(harness, target)? {
        scope::check_within(harness, target, &request.ate, &parent)?;
    }
    match target {
        Target::Task { .. } | Target::Story { .. } => {
            store::save(harness, Write::Grant(record.clone()))?
        }
        Target::Spec(_) => grant_spec(harness, record.clone())?,
        Target::Project(_) => return grant_project(harness, record),
    }
    Ok(Granted {
        record,
        children: Vec::new(),
        skipped: Vec::new(),
    })
}
