//! Arquivos das tarefas abertas que seguram a proposta de commit (SPEC-108, RF-09, CB-08).

use std::path::Path;

use anyhow::Result;

use crate::changes;
use crate::commands::autonomy::scope;
use crate::commands::cycle::commit_plan::report_paths;
use crate::commands::quick::task_ref;
use crate::commands::task::{is_task_folder, status_of, Tasks};
use crate::harness::Harness;

/// Arquivos mudados pela tarefa ainda aberta.
pub(crate) fn open_files(
    harness: &Harness,
    spec: &str,
    task: &str,
    file: &Path,
) -> Result<Vec<String>> {
    if !is_task_folder(file) {
        return Ok(Vec::new());
    }
    let report = changes::report(harness, spec, task)?;
    Ok(report_paths(&report))
}

/// Tarefas abertas de todas as specs, com os arquivos mudados; vazio fora da avulsa, que só ela
/// divide arquivos com tarefas de qualquer spec.
pub(crate) fn spec_blockers(tasks: &Tasks, spec: &str) -> Result<Vec<(String, Vec<String>)>> {
    let mut blockers = Vec::new();
    if !task_ref::is_quick_id(spec) {
        return Ok(blockers);
    }
    for owner in scope::specs_with_tasks(&tasks.harness) {
        for name in scope::tasks_of(&tasks.harness, &owner) {
            let file = tasks.task_file(&owner, &name);
            if tasks.status.closed(&status_of(&file)) {
                continue;
            }
            let paths = open_files(&tasks.harness, &owner, &name, &file)?;
            blockers.push((format!("{owner}/{name}"), paths));
        }
    }
    Ok(blockers)
}
