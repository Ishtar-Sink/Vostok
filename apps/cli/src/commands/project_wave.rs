//! Onda do projeto gravada no front-matter das specs filhas (SPEC-117, RF-17 a RF-21, RN-10).

use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::commands::project::{self, ProposedSpec};
use crate::commands::spec::frontmatter_put;
use crate::harness::Harness;
use crate::support::frontmatter_get;

const FIELD: &str = "project_wave";

fn wave_of(row: &ProposedSpec) -> Option<&str> {
    let wave = row.wave.trim();
    (!wave.is_empty() && wave.chars().all(|c| c.is_ascii_digit())).then_some(wave)
}

/// Grava a onda da linha na spec recém-criada; linha sem onda não grava o campo.
pub fn put(path: &Path, row: &ProposedSpec) -> Result<()> {
    match wave_of(row) {
        Some(wave) => frontmatter_put(path, FIELD, wave),
        None => Ok(()),
    }
}

/// Retira o campo da spec que saiu do projeto.
pub fn clear(path: &Path) -> Result<()> {
    project::frontmatter_remove(path, FIELD)
}

/// Leva o arquivo à onda desejada; `fill_only` só preenche o campo ausente. Devolve se mudou.
fn apply(path: &Path, wanted: Option<&str>, fill_only: bool) -> Result<bool> {
    let current = frontmatter_get(path, FIELD).unwrap_or_default();
    let current = current.trim_matches('"');
    match wanted {
        Some(wave) if wave != current && (!fill_only || current.is_empty()) => {
            frontmatter_put(path, FIELD, wave)?;
            Ok(true)
        }
        None if !fill_only && !current.is_empty() => {
            project::frontmatter_remove(path, FIELD)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn decomposition_of(harness: &Harness, project_id: &str) -> Vec<ProposedSpec> {
    let path = project::project_dir(harness, project_id).join(project::DECOMPOSITION_FILE);
    project::proposed_specs(&fs::read_to_string(path).unwrap_or_default())
}

fn sync_children(harness: &Harness, project_id: &str, fill_only: bool) -> Result<Vec<String>> {
    let mut changed: Vec<String> = Vec::new();
    for row in decomposition_of(harness, project_id) {
        let Some(spec_id) = row.spec.clone() else {
            continue;
        };
        let mut touched = false;
        for file in project::spec_files(harness, &spec_id)? {
            let parent = frontmatter_get(&file, "parent").unwrap_or_default();
            if parent.trim_matches('"') != project_id {
                continue;
            }
            touched |= apply(&file, wave_of(&row), fill_only)?;
        }
        if touched && !changed.contains(&spec_id) {
            changed.push(spec_id);
        }
    }
    Ok(changed)
}

/// Ressincroniza a onda das specs filhas depois de um ajuste da decomposição (RF-18).
pub fn refresh(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    sync_children(harness, project_id, false)
}

/// Grava a onda da spec vinculada ao projeto; fora da decomposição, retira o campo (RF-19).
pub fn sync_spec(harness: &Harness, project_id: &str, spec_id: &str) -> Result<()> {
    let rows = decomposition_of(harness, project_id);
    let row = rows.iter().find(|row| row.spec.as_deref() == Some(spec_id));
    let wanted = row.and_then(wave_of);
    for file in project::spec_files(harness, spec_id)? {
        apply(&file, wanted, false)?;
    }
    Ok(())
}

/// Preenche a onda ausente das specs filhas de todos os projetos (RF-21).
pub fn backfill(harness: &Harness) -> Result<Vec<String>> {
    let Ok(entries) = fs::read_dir(project::projects_dir(harness)) else {
        return Ok(Vec::new());
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| project::is_project_id(name))
        .collect();
    names.sort();
    let mut lines = Vec::new();
    for project_id in names {
        for spec_id in sync_children(harness, &project_id, true)? {
            lines.push(format!("{spec_id} ({project_id})"));
        }
    }
    Ok(lines)
}
