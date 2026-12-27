//! Busca e validação da spec que recebe um ajuste (SPEC-113, RF-08 e RF-09).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::spec::{find_by_id, parse_number, refined_errors, Specs};
use crate::support::frontmatter_get;

pub(crate) fn find_adjustable(specs: &Specs, spec_id: &str) -> Result<PathBuf> {
    find_adjustable_with(specs, spec_id, false)
}

pub(crate) fn find_adjustable_with(
    specs: &Specs,
    spec_id: &str,
    accept_planned: bool,
) -> Result<PathBuf> {
    let refined_dir = specs.refined_dir()?;
    let Some(refined) = find_by_id(&refined_dir, spec_id) else {
        if find_by_id(&specs.draft_dir()?, spec_id).is_some() {
            bail!("a spec {spec_id} ainda não foi refinada; só specs refinadas são ajustadas");
        }
        bail!(
            "spec refinada {spec_id} não encontrada em {}",
            refined_dir.display()
        );
    };
    let status = frontmatter_get(&refined, "status").unwrap_or_default();
    let refined_status = specs.status("refined")?;
    let approved_status = specs.status("approved")?;
    if status == specs.status("planned")? && accept_planned {
        return Ok(refined);
    }
    if status == specs.status("planned")? {
        bail!("a spec {spec_id} está com status '{status}': as tarefas já foram criadas, e mudá-la exige um novo ciclo");
    }
    if status != refined_status && status != approved_status {
        bail!("a spec {spec_id} está com status '{status}'; só specs com status '{refined_status}' ou '{approved_status}' são ajustadas");
    }
    Ok(refined)
}

pub(crate) fn validate_adjustable(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_adjustable_with(specs, spec_id, true)?;
    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        bail!(
            "a spec refinada {spec_id} tem problemas:\n{}",
            errors.join("\n")
        );
    }
    println!("Spec refinada {spec_id} válida: {}", refined.display());
    println!("Próximo ajuste: {}", next_adjustment(&refined));
    Ok(())
}

/// Número que o próximo ajuste recebe no histórico da spec.
pub(crate) fn next_adjustment(refined: &Path) -> u64 {
    frontmatter_get(refined, "adjustments")
        .ok()
        .and_then(|value| parse_number(&value))
        .unwrap_or(0)
        + 1
}
