//! Regra do aval próprio da spec filha de um projeto (SPEC-120): a trava do grant, o fim do aval
//! pelo projeto, a origem no status e as filhas puladas no aval do projeto. Fica fora de
//! `spec.rs` e `project.rs`, que já passam de 420 linhas.

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use crate::commands::project::{self, ChildSpec, ProjectAutonomyState};
use crate::commands::spec::{self, AutonomyState};
use crate::harness::Harness;
use crate::support::frontmatter_get;

const OWN_PROJECT_STATUSES: [&str; 2] = ["approved", "clear"];

/// Recusa o aval próprio da spec filha com o projeto fora de approved e clear ou com a spec em
/// rascunho; a spec avulsa e a de projeto ausente seguem sem trava.
pub(crate) fn check_own_grant(
    harness: &Harness,
    spec_id: &str,
    file: &Path,
    draft_status: &str,
) -> Result<()> {
    let content = fs::read_to_string(file).unwrap_or_default();
    let Some(parent) = project::spec_parent(&content) else {
        return Ok(());
    };
    let Some(project_status) = project::project_status(harness, &parent) else {
        return Ok(());
    };
    let spec_status = frontmatter_get(file, "status").unwrap_or_default();
    if !OWN_PROJECT_STATUSES.contains(&project_status.as_str()) {
        bail!("aval recusado para a {spec_id}: o projeto {parent} está em {project_status} e a spec em {spec_status}; o aval próprio de uma spec filha pede o projeto approved ou clear, com a decomposição aprovada");
    }
    if spec_status == draft_status {
        bail!("aval recusado para a {spec_id}: a spec está em {spec_status} e o projeto {parent} em {project_status}; o aval próprio de uma spec filha pede a spec refined, approved ou planned: refine a spec antes do aval");
    }
    Ok(())
}

/// Motivo do fim do aval de uma spec filha pelo projeto; None quando o projeto não o encerra.
pub(crate) fn end_reason(
    harness: &Harness,
    parent: Option<&str>,
    granted_by: Option<&str>,
) -> Option<String> {
    if let Some(project_id) = granted_by {
        let reason = match project::project_autonomy_state(harness, project_id) {
            Ok((ProjectAutonomyState::Active, _)) => None,
            Ok((ProjectAutonomyState::Missing, _)) => {
                Some(format!("o projeto {project_id} não tem aval"))
            }
            Ok((ProjectAutonomyState::Revoked, _)) => {
                Some(format!("o aval do projeto {project_id} foi revogado"))
            }
            Ok((ProjectAutonomyState::Ended(reason), _)) => Some(reason),
            Err(_) => Some(format!("o projeto {project_id} não foi encontrado")),
        };
        if reason.is_some() {
            return reason;
        }
    }
    let project_id = parent?;
    let status = project::project_status(harness, project_id)?;
    (!OWN_PROJECT_STATUSES.contains(&status.as_str()))
        .then(|| format!("o projeto {project_id} saiu de approved e clear e está em {status}"))
}

/// Linha do status que diz de onde veio o aval da spec filha; None para a spec avulsa.
pub(crate) fn origin_line(
    spec_id: &str,
    file: Option<&Path>,
    granted_by: Option<&str>,
) -> Option<String> {
    if let Some(project_id) = granted_by {
        return Some(format!(
            "Aval dado pelo projeto {project_id} (vostok project autonomy grant {project_id})."
        ));
    }
    let content = fs::read_to_string(file?).unwrap_or_default();
    let parent = project::spec_parent(&content)?;
    Some(format!(
        "Aval próprio da {spec_id}, não dado pelo projeto {parent}."
    ))
}

/// Separa as filhas com aval próprio ativo, que o aval do projeto pula; devolve as demais e as
/// puladas com o destino do aval, na ordem recebida.
pub(crate) fn split_own(
    harness: &Harness,
    kids: Vec<ChildSpec>,
) -> (Vec<ChildSpec>, Vec<(String, String)>) {
    let mut others = Vec::new();
    let mut skipped = Vec::new();
    for child in kids {
        match spec::autonomy_state(harness, &child.id) {
            Ok((AutonomyState::Active, Some(aval), _)) if aval.projeto.is_none() => {
                skipped.push((child.id, aval.ate));
            }
            _ => others.push(child),
        }
    }
    (others, skipped)
}

/// Linha da saída do aval do projeto com as filhas puladas; None sem nenhuma.
pub(crate) fn skipped_line(skipped: &[(String, String)]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let items: Vec<String> = skipped
        .iter()
        .map(|(id, ate)| format!("{id} (até {ate})"))
        .collect();
    Some(format!(
        "Specs filhas puladas, com aval próprio: {}.",
        items.join(", ")
    ))
}
