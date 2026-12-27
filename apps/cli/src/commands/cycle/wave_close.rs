//! `vostok task wave close`: verificação, personas `after_check` e evidências antecipadas da onda (SPEC-111, RF-08).

use std::process::Command;

use anyhow::{Context, Result};

use super::wave_close_out;
use super::wave_plan::{self, OutKind, Row};
use crate::commands::review::{change_paths_of, pattern_matches};
use crate::commands::review_code::{self, Pending};
use crate::commands::task::{status_of, Tasks};
use crate::harness::Harness;

const AFTER_CHECK: &str = "after_check";
const PENDING_HEADER: &str = "Evidências a conferir";
const EVIDENCE_LINE: &str = "- EV-";
const REASON_NOT_STARTED: &str = "ainda não iniciada";
const REASON_NOT_RUNNING: &str = "status {status} fora da execução";

pub(super) enum Verdict {
    Outside(String),
    CheckFailed,
    ReviewPending(Pending),
    EvidenceFailed,
    Generated,
}

pub(super) struct Persona {
    pub name: String,
    pub blocks: bool,
}

pub(super) struct Item {
    pub id: String,
    pub status: String,
    pub verdict: Verdict,
    pub personas: Vec<Persona>,
    pub pending: Vec<String>,
    pub notice: Option<String>,
}

pub(super) struct Closing {
    pub spec: String,
    pub wave: usize,
    pub items: Vec<Item>,
}

impl Closing {
    pub(super) fn running(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|item| !matches!(item.verdict, Verdict::Outside(_)))
    }
}

/// Roda o mesmo binário, como o `decision.rs`, para a saída do `check` e do `evidence` não se misturar com a do fechamento.
fn call(args: &[&str]) -> Result<(bool, String)> {
    let exe = std::env::current_exe().context("não foi possível achar o executável do vostok")?;
    let output = Command::new(exe)
        .args(args)
        .output()
        .context("não foi possível rodar o vostok")?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    ))
}

fn pending_ids(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .skip_while(|line| !line.starts_with(PENDING_HEADER))
        .skip(1)
        .take_while(|line| line.starts_with(EVIDENCE_LINE))
        .filter_map(|line| line.trim_start_matches("- ").split_whitespace().next())
        .map(str::to_string)
        .collect()
}

fn personas_of(tasks: &Tasks, spec: &str, task: &str) -> Result<Vec<Persona>> {
    let paths = change_paths_of(&tasks.harness, spec, task)?;
    let personas = review_code::other_reviewers(&tasks.harness, &tasks.find_task(spec, task)?)?
        .into_iter()
        .filter(|reviewer| reviewer.momento == AFTER_CHECK)
        .filter(|reviewer| {
            reviewer
                .quando
                .iter()
                .any(|pattern| paths.iter().any(|path| pattern_matches(pattern, path)))
        })
        .map(|reviewer| Persona {
            name: reviewer.name,
            blocks: reviewer.bloqueia,
        })
        .collect();
    Ok(personas)
}

fn is_running_status(tasks: &Tasks, status: &str) -> bool {
    let known = &tasks.status;
    [&known.in_progress, &known.awaiting_review, &known.executed]
        .iter()
        .any(|running| running.as_str() == status)
}

fn item(row: &Row, verdict: Verdict) -> Item {
    Item {
        id: row.id.clone(),
        status: row.status.clone(),
        verdict,
        personas: Vec::new(),
        pending: Vec::new(),
        notice: None,
    }
}

fn outside(row: &Row) -> Item {
    let reason = match &row.out {
        Some(out) if out.kind != OutKind::Started => out.reason.clone(),
        Some(_) => REASON_NOT_RUNNING.replace("{status}", &row.status),
        None => REASON_NOT_STARTED.to_string(),
    };
    item(row, Verdict::Outside(reason))
}

fn close_task(tasks: &Tasks, spec: &str, row: &Row) -> Result<Item> {
    let (checked, _) = call(&["task", "check", spec, &row.id])?;
    if !checked {
        return Ok(item(row, Verdict::CheckFailed));
    }
    if let Some(pending) = review_code::pending(&tasks.harness, spec, &row.id)? {
        return Ok(item(row, Verdict::ReviewPending(pending)));
    }
    let notice = review_code::notice(&tasks.harness, spec, &row.id)?;
    let personas = personas_of(tasks, spec, &row.id)?;
    let (generated, stdout) = call(&["task", "evidence", spec, &row.id, "--antecipada"])?;
    if !generated {
        return Ok(Item {
            notice,
            ..item(row, Verdict::EvidenceFailed)
        });
    }
    let status = status_of(&tasks.find_task(spec, &row.id)?);
    Ok(Item {
        status,
        personas,
        pending: pending_ids(&stdout),
        notice,
        ..item(row, Verdict::Generated)
    })
}

/// IDs das tarefas em execução da onda, que o portão do aval confere antes do fechamento.
pub(crate) fn running_ids(harness: &Harness, spec: &str, wave: u32) -> Vec<String> {
    let Ok(tasks) = Tasks::new(harness.clone()) else {
        return Vec::new();
    };
    let Ok(plan) = wave_plan::build(&tasks, spec, Some(wave)) else {
        return Vec::new();
    };
    plan.rows
        .iter()
        .filter(|row| is_running_status(&tasks, &row.status))
        .map(|row| row.id.clone())
        .collect()
}

pub(super) fn run(spec: &str, wave: u32, json: bool) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let plan = wave_plan::build(&tasks, spec, Some(wave))?;
    let mut rows: Vec<&Row> = plan.rows.iter().collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let mut items = Vec::new();
    for row in rows {
        items.push(if is_running_status(&tasks, &row.status) {
            close_task(&tasks, spec, row)?
        } else {
            outside(row)
        });
    }
    let closing = Closing {
        spec: spec.to_string(),
        wave: plan.wave,
        items,
    };
    wave_close_out::emit(&closing, json)
}
