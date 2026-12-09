//! Voltas, retrabalho, tempo pelo registro e perguntas, contados dos arquivos que a CLI já grava (SPEC-104 RF-15).

use std::fs;
use std::path::{Path, PathBuf};

use crate::commands::record_time::record_seconds;
use crate::commands::spec::decisions_file;
use crate::harness::Harness;
use crate::support::{config_get, markdown_cell, markdown_section, markdown_table_rows};

const STATE_FILE: &str = "estado.yml";
const RECORD_FILE: &str = "registro.md";
const RECORD_SECTION: &str = "Registro de execução";
const TASK_PREFIX: &str = "TASK-";
const ANSWER_STAGE: &str = "resposta";
const FAILED: &str = "failed";
const BLOCKED: &str = "blocked";
const LOOP_STAGES: [&str; 2] = ["testes", "regressão"];
const REJECTION_STAGE: &str = "rejeição";
const REVIEW_STAGE: &str = "conferência";
const REFUSED_DETAIL: &str = " recusada";

/// Colunas do registro de execução: data, etapa, resultado e detalhe.
const DATE_COLUMN: usize = 2;
const STAGE_COLUMN: usize = 3;
const RESULT_COLUMN: usize = 4;
const DETAIL_COLUMN: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskCounters {
    pub id: String,
    pub loops: u64,
    pub rework: u64,
    pub record_seconds: u64,
}

/// Contadores de cada tarefa em pasta da spec, ativa ou arquivada, em ordem de nome.
pub fn task_counters(harness: &Harness, spec_id: &str) -> Vec<TaskCounters> {
    let Some(dir) = spec_tasks_dir(harness, spec_id) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut tasks: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_task_dir(path))
        .collect();
    tasks.sort();
    tasks.iter().filter_map(|path| counters_of(path)).collect()
}

fn spec_tasks_dir(harness: &Harness, spec_id: &str) -> Option<PathBuf> {
    let active = harness.path("tasks").ok().map(|dir| dir.join(spec_id));
    let archived = harness
        .path("archive")
        .ok()
        .map(|dir| dir.join(spec_id).join("tasks"));
    [active, archived]
        .into_iter()
        .flatten()
        .find(|dir| dir.is_dir())
}

fn is_task_dir(path: &Path) -> bool {
    let named = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(TASK_PREFIX));
    named && path.join(STATE_FILE).is_file()
}

fn counters_of(dir: &Path) -> Option<TaskCounters> {
    let id = dir.file_name()?.to_str()?.to_string();
    let adjustments = config_get(&dir.join(STATE_FILE), "adjustments")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let rows = record_rows(&dir.join(RECORD_FILE));
    let dates: Vec<i64> = rows
        .iter()
        .filter_map(|row| record_seconds(&markdown_cell(row, DATE_COLUMN)))
        .collect();
    let span = match (dates.iter().min(), dates.iter().max()) {
        (Some(first), Some(last)) => u64::try_from(last - first).unwrap_or(0),
        _ => 0,
    };
    Some(TaskCounters {
        id,
        loops: rows.iter().filter(|row| is_loop(row)).count() as u64,
        rework: adjustments + rows.iter().filter(|row| is_rework(row)).count() as u64,
        record_seconds: span,
    })
}

fn record_rows(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|content| markdown_section(&content, RECORD_SECTION))
        .map(|section| markdown_table_rows(&section))
        .unwrap_or_default()
}

/// Teste ou regressão com falha, ou tarefa bloqueada.
fn is_loop(row: &str) -> bool {
    let result = markdown_cell(row, RESULT_COLUMN);
    let stage = markdown_cell(row, STAGE_COLUMN);
    result == BLOCKED || (result == FAILED && LOOP_STAGES.contains(&stage.as_str()))
}

/// Evidência rejeitada ou conferência recusada.
fn is_rework(row: &str) -> bool {
    let stage = markdown_cell(row, STAGE_COLUMN);
    stage == REJECTION_STAGE
        || (stage == REVIEW_STAGE && markdown_cell(row, DETAIL_COLUMN).contains(REFUSED_DETAIL))
}

/// Respostas do usuário registradas nas decisões da spec.
pub fn questions(harness: &Harness, spec_id: &str) -> u64 {
    let Ok(path) = decisions_file(harness, spec_id) else {
        return 0;
    };
    let Ok(content) = fs::read_to_string(path) else {
        return 0;
    };
    markdown_table_rows(&content)
        .iter()
        .filter(|row| markdown_cell(row, STAGE_COLUMN) == ANSWER_STAGE)
        .count() as u64
}
