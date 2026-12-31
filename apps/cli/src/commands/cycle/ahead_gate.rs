//! Recusa do `task evidence --antecipada` sem uma verificação aprovada para o código atual (SPEC-111, RF-21).

use std::path::Path;

use anyhow::{bail, Result};

use crate::commands::subtask::gate;
use crate::commands::task::{status_of, TaskDoc, Tasks};
use crate::support::config_get;

const BASH_FENCE: &str = "```bash";
const REUSE_KEY: &str = "verification_reuse";
const REUSE_NEVER: &str = "nunca";
const REFUSAL: &str = "a tarefa {task} não tem um vostok task check aprovado para o código atual; rode vostok task check {spec} {task} e depois vostok task evidence {spec} {task} --antecipada; nada foi gerado";

fn is_running(tasks: &Tasks, file: &Path) -> bool {
    let status = status_of(file);
    let known = &tasks.status;
    [&known.in_progress, &known.awaiting_review, &known.executed].contains(&&status)
}

/// Sem bloco de verificação o `check` nem roda, então não há o que um `check` aprove.
fn has_verification_block(file: &Path) -> Result<bool> {
    let text = TaskDoc::at(file).text()?;
    Ok(text.lines().any(|line| line.trim_end() == BASH_FENCE))
}

/// Com `nunca` o harness não grava rodada, e exigi-la bloquearia o projeto para sempre.
fn reuse_is_never(tasks: &Tasks) -> bool {
    config_get(&tasks.harness.config_file("tasks.yml"), REUSE_KEY)
        .is_ok_and(|value| value == REUSE_NEVER)
}

pub(crate) fn evidence(tasks: &Tasks, spec: &str, task: &str, skip_reuse: bool) -> Result<()> {
    let file = gate::find_closed(tasks, spec, task)?;
    let needs_check = is_running(tasks, &file)
        && has_verification_block(&file)?
        && !reuse_is_never(tasks)
        && tasks.valid_run(&file)?.is_none();
    if needs_check {
        bail!(
            "{}",
            REFUSAL.replace("{task}", task).replace("{spec}", spec)
        );
    }
    tasks.evidence_ahead(spec, task, skip_reuse)
}
