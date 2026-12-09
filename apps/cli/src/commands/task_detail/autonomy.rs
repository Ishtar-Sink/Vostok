//! Tarefas a detalhar na aprovação em lote e no próximo portão do aval (SPEC-109, RF-18, RF-19).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::super::task::{status_of, task_entries, task_id_of};
use crate::harness::Harness;
use crate::support::config_get;

const SKIPPED_LINE: &str = "A detalhar, fora da aprovação: ";

fn task_path(dir: &Path, id: &str) -> PathBuf {
    let folder = dir.join(id);
    if folder.is_dir() {
        folder
    } else {
        dir.join(format!("{id}.md"))
    }
}

/// Pendentes detalhadas da spec; as a detalhar ficam fora do `--all` e são citadas (RF-18, CB-11).
pub(crate) fn approvable_pending(dir: &Path, pending: &str, spec: &str) -> Result<Vec<PathBuf>> {
    let (to_detail, detailed): (Vec<PathBuf>, Vec<PathBuf>) = task_entries(dir)?
        .into_iter()
        .filter(|file| status_of(file) == pending)
        .partition(|file| super::is_to_detail(file, pending));
    let skipped: Vec<String> = to_detail.iter().map(|file| task_id_of(file)).collect();
    let line = format!("{SKIPPED_LINE}{}", skipped.join(", "));
    if detailed.is_empty() {
        if skipped.is_empty() {
            bail!("a spec {spec} não tem tarefas com status '{pending}'");
        }
        bail!("a spec {spec} não tem tarefas com status '{pending}'\n{line}");
    }
    if !skipped.is_empty() {
        println!("{line}");
    }
    Ok(detailed)
}

/// Portão das pendentes da onda: detalhar as prontas antes de aprovar as detalhadas (RF-19, CB-12).
pub(crate) fn wave_gate(
    harness: &Harness,
    spec_id: &str,
    wave: usize,
    pending_ids: &[String],
) -> Result<Option<(String, String)>> {
    let dir = harness.path("tasks")?.join(spec_id);
    let pending = config_get(&harness.config_file("tasks.yml"), "status.pending")?;
    let mut ready = Vec::new();
    let mut detailed = Vec::new();
    for id in pending_ids {
        let file = task_path(&dir, id);
        if !super::is_to_detail(&file, &pending) {
            detailed.push(id.clone());
        } else if super::open_dependencies(&dir, &file, harness).is_empty() {
            ready.push(id.clone());
        }
    }
    if !ready.is_empty() {
        return Ok(Some((
            format!("adjust-task {spec_id} {}", ready.join(" ")),
            format!(
                "a(s) tarefa(s) {} está(ão) pronta(s) para detalhar",
                ready.join(", ")
            ),
        )));
    }
    if !detailed.is_empty() {
        return Ok(Some((
            format!("approve-task {spec_id} {}", detailed.join(" ")),
            format!("a onda {wave} tem tarefas pendentes de aprovação"),
        )));
    }
    Ok(None)
}
