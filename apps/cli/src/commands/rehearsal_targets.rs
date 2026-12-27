//! Escolha das tarefas do ensaio: as que ainda não começaram, sem as dispensadas por não terem
//! risco (SPEC-130, RF-13).

use std::path::PathBuf;

use anyhow::{bail, Result};

use super::task::{status_of, task_entries, task_id_of, Tasks};
use super::task_flow::skips_preparation;

pub(crate) struct Targets {
    pub files: Vec<PathBuf>,
    pub skipped: Vec<String>,
}

pub(crate) fn select(tasks: &Tasks, spec: &str, ids: &[String]) -> Result<Targets> {
    let files = if ids.is_empty() {
        all_files(tasks, spec)?
    } else {
        cited_files(tasks, spec, ids)?
    };
    let tasks_yml = tasks.harness.config_file("tasks.yml");
    let mut targets = Targets {
        files: Vec::new(),
        skipped: Vec::new(),
    };
    for file in files {
        if skips_preparation(&file, &tasks_yml)? {
            targets.skipped.push(task_id_of(&file));
        } else {
            targets.files.push(file);
        }
    }
    Ok(targets)
}

fn all_files(tasks: &Tasks, spec: &str) -> Result<Vec<PathBuf>> {
    let spec_dir = tasks.tasks_root.join(spec);
    let prefix = format!("{}-", tasks.cfg("id.prefix")?);
    let mut files = Vec::new();
    if spec_dir.is_dir() {
        for file in task_entries(&spec_dir)? {
            let id = task_id_of(&file);
            if !id.starts_with(&prefix) || status_of(&file) == tasks.status.done {
                continue;
            }
            if tasks.rehearsal_started(&file)? {
                eprintln!(
                    "- {id}: já iniciada (status '{}'); fora do ensaio",
                    status_of(&file)
                );
                continue;
            }
            files.push(file);
        }
    }
    if files.is_empty() {
        bail!("a {spec} não tem tarefas para ensaiar antes do vostok task start");
    }
    Ok(files)
}

fn cited_files(tasks: &Tasks, spec: &str, ids: &[String]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for task in ids {
        let file = tasks.find_task(spec, task)?;
        if !files.contains(&file) {
            files.push(file);
        }
    }
    for file in &files {
        if tasks.rehearsal_started(file)? {
            bail!(
                "a tarefa {} já foi iniciada (status '{}'); o ensaio vale só antes do vostok task start; nenhum comando foi rodado",
                task_id_of(file),
                status_of(file)
            );
        }
    }
    Ok(files)
}
