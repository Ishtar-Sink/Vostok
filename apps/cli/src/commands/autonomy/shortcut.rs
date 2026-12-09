//! Atalhos `vostok spec autonomy` e `vostok project autonomy` do `vostok conduct` (SPEC-103, RF-29).

use anyhow::{bail, Result};

use super::conduct::{self, Gate};
use super::grant::{self, GrantRequest};
use super::record::Target;
use super::store;
use crate::commands::child_autonomy;
use crate::commands::project::{self, ProjectAutonomyState};
use crate::commands::spec::{self, Autonomy, AutonomyState, Specs};
use crate::harness::Harness;
use crate::support;

const GRANT_NEEDS_REASON: &str = "o aval precisa das palavras do usuário em --motivo";
const REVOKE_NEEDS_REASON: &str = "a revogação precisa das palavras do usuário em --motivo";

fn specs(harness: &Harness) -> Specs {
    Specs {
        harness: harness.clone(),
    }
}

fn obsolete_notice(command: &str, id: &str) {
    eprintln!("Aviso: vostok {command} autonomy grant está obsoleto; use vostok conduct propose {id} e vostok conduct grant {id} --versao <v>.");
}

fn request(ate: &str, motivo: &str) -> GrantRequest {
    GrantRequest {
        ate: ate.to_string(),
        motivo: motivo.to_string(),
        versao: None,
    }
}

/// `vostok spec autonomy grant`: grava o aval da spec com o plano calculado na hora.
pub fn spec_grant(harness: &Harness, spec_id: &str, ate: &str, motivo: &str) -> Result<()> {
    if motivo.trim().is_empty() {
        bail!(GRANT_NEEDS_REASON);
    }
    spec::check_grant(harness, spec_id, ate)?;
    let target = Target::Spec(spec_id.to_string());
    let granted = grant::grant(harness, &target, &request(ate, motivo.trim()))?;
    println!(
        "Aval de condução autônoma gravado na {spec_id}: desde {}, até {ate}. Vale só para a {spec_id}.",
        granted.record.desde
    );
    obsolete_notice("spec", spec_id);
    Ok(())
}

/// `vostok project autonomy grant`: grava o aval do projeto e o das specs filhas sem aval próprio.
pub fn project_grant(harness: &Harness, project_id: &str, ate: &str, motivo: &str) -> Result<()> {
    if motivo.trim().is_empty() {
        bail!(GRANT_NEEDS_REASON);
    }
    if let (ProjectAutonomyState::Active, Some(current)) =
        project::project_autonomy_state(harness, project_id)?
    {
        bail!(
            "o {project_id} já está sob o aval até {}; revogue antes com vostok project autonomy revoke {project_id}",
            current.ate
        );
    }
    let target = Target::Project(project_id.to_string());
    let granted = grant::grant(harness, &target, &request(ate, motivo.trim()))?;
    println!(
        "Aval do projeto gravado no {project_id}: até {ate}, para {} specs filhas: {}.",
        granted.children.len(),
        granted.children.join(", ")
    );
    if let Some(line) = child_autonomy::skipped_line(&granted.skipped) {
        println!("{line}");
    }
    obsolete_notice("project", project_id);
    Ok(())
}

/// `vostok spec autonomy revoke`: revoga o aval da spec e, junto, o das tarefas dela.
pub fn spec_revoke(harness: &Harness, spec_id: &str, motivo: &str) -> Result<()> {
    if motivo.trim().is_empty() {
        bail!(REVOKE_NEEDS_REASON);
    }
    if spec::find_spec_any(&specs(harness), spec_id)?.is_none() {
        bail!("a {spec_id} não está sob o aval");
    }
    let target = Target::Spec(spec_id.to_string());
    if store::load(harness, &target)?
        .filter(|record| !record.is_revoked())
        .is_none()
    {
        bail!("a {spec_id} não está sob o aval");
    }
    conduct::revoke(harness, &target, motivo)?;
    println!("Aval da {spec_id} revogado.");
    Ok(())
}

/// `vostok project autonomy revoke`: revoga o aval do projeto e lista só as specs filhas revogadas.
pub fn project_revoke(harness: &Harness, project_id: &str, motivo: &str) -> Result<()> {
    if motivo.trim().is_empty() {
        bail!(REVOKE_NEEDS_REASON);
    }
    let current = project::project_autonomy_state(harness, project_id)?.1;
    if current.is_none_or(|autonomy| autonomy.revogado.is_some()) {
        bail!("o {project_id} não está sob o aval");
    }
    let kids: Vec<String> = project::children(harness, project_id)?
        .into_iter()
        .map(|child| child.id)
        .collect();
    let target = Target::Project(project_id.to_string());
    let revoked = conduct::revoke(harness, &target, motivo)?;
    let filtered: Vec<String> = kids.into_iter().filter(|id| revoked.contains(id)).collect();
    println!(
        "Aval do {project_id} revogado; specs filhas revogadas: {}.",
        project::id_list(&filtered)
    );
    Ok(())
}

/// `vostok spec autonomy status`: o estado do aval da spec; sai com 1 sem aval ativo.
pub fn spec_status(harness: &Harness, spec_id: &str) -> Result<()> {
    let (state, autonomy, status) = spec::autonomy_state(harness, spec_id)?;
    let autonomy = autonomy.unwrap_or_default();
    match state {
        AutonomyState::Active => return print_active(harness, spec_id, &autonomy, &status),
        AutonomyState::Missing => {
            println!("A {spec_id} não está sob o aval de condução autônoma.");
            for (other, _, _) in spec::active_autonomies(harness) {
                if other != spec_id {
                    println!("O aval ativo é da {other} e vale só para ela.");
                }
            }
        }
        AutonomyState::Revoked => println!(
            "O aval da {spec_id} foi revogado em {} (\"{}\"); só um novo grant, com as palavras do usuário, devolve a autonomia.",
            autonomy.revogado.unwrap_or_default(),
            autonomy.revogado_motivo.unwrap_or_default()
        ),
        AutonomyState::Ended => println!(
            "O aval da {spec_id} terminou: a spec chegou a {status} (até {}).",
            autonomy.ate
        ),
        AutonomyState::RuleChanged => print_rule_changed(harness, spec_id, &autonomy)?,
        AutonomyState::LimitReached => println!(
            "O aval da {spec_id} atingiu o limite de {} decisões (max_decisions em config/autonomy.yml); pergunte ao usuário antes de seguir: só um novo grant, com as palavras do usuário, abre outro ciclo.",
            spec::max_decisions(harness)?
        ),
    }
    support::exit_failure()
}

fn print_rule_changed(harness: &Harness, spec_id: &str, autonomy: &Autonomy) -> Result<()> {
    let project_reason = spec::find_spec_any(&specs(harness), spec_id)?
        .and_then(|file| spec::project_block(harness, &file, autonomy));
    match project_reason {
        Some(reason) => println!(
            "O aval da {spec_id} terminou com o projeto: {reason}; pergunte ao usuário antes de seguir."
        ),
        None => println!(
            "A regra de confiança mudou desde o aval (config/autonomy.yml); pergunte ao usuário antes de seguir."
        ),
    }
    Ok(())
}

fn print_active(harness: &Harness, spec_id: &str, autonomy: &Autonomy, status: &str) -> Result<()> {
    let limit = match spec::max_decisions(harness)? {
        0 => "sem limite".to_string(),
        limit => limit.to_string(),
    };
    let effects = spec::authorized_effects(harness);
    let effects = if effects.is_empty() {
        "nenhum".to_string()
    } else {
        effects.join(", ")
    };
    println!(
        "A {spec_id} está sob o aval de condução autônoma: desde {}, até {}, dado em {}. Status atual: {status}.",
        autonomy.desde, autonomy.ate, autonomy.data
    );
    println!(
        "Decisões registradas: {}",
        spec::decisions_count(harness, spec_id, &autonomy.data)
    );
    println!("Limite de decisões: {limit}");
    println!(
        "Conferência das evidências: {}",
        spec::evidence_review(harness)
    );
    println!("Efeitos externos autorizados: {effects}");
    let file = spec::find_spec_any(&specs(harness), spec_id)?;
    let projeto = autonomy.projeto.as_deref();
    if let Some(line) = child_autonomy::origin_line(spec_id, file.as_deref(), projeto) {
        println!("{line}");
    }
    println!("O aval vale só para a {spec_id}.");
    Ok(())
}

/// `vostok spec autonomy next`: o portão seguinte da spec ou a parada com o motivo.
pub fn spec_next(harness: &Harness, spec_id: &str, detalhe: bool) -> Result<()> {
    let specs = specs(harness);
    match spec::next_gate(&specs, spec_id)? {
        spec::Step::Gate { next, reason } => {
            let (_, autonomy, _) = spec::autonomy_state(harness, spec_id)?;
            let since = autonomy.map(|autonomy| autonomy.data).unwrap_or_default();
            let gate = Gate {
                spec_id,
                since: &since,
                next: &next,
                reason: &reason,
            };
            conduct::print_gate(&specs, &gate, detalhe);
            Ok(())
        }
        spec::Step::Stop(reason) => {
            println!("Parar: {reason}");
            support::exit_failure()
        }
    }
}
