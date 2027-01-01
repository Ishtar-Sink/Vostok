//! Custo, tempo e recusas de cada história no relatório de métricas (SPEC-115, RF-27).

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{json, Value};

use super::report::{TaskLine, NO_DATA, SEPARATOR};
use crate::commands::story::store::{self, Record};
use crate::harness::Harness;

#[derive(Debug, Clone)]
pub(crate) struct StoryLine {
    id: String,
    title: String,
    tasks: Vec<String>,
    /// Tokens equivalentes, chamadas e segundos ativos; `None` quando nenhuma tarefa foi medida.
    measured: Option<(u64, u64, u64)>,
    record_seconds: u64,
    rejections: usize,
}

impl StoryLine {
    fn new(record: Record, tasks: &[TaskLine]) -> Self {
        let own = || tasks.iter().filter(|task| record.tasks.contains(&task.id));
        let measured = own()
            .filter_map(|task| task.metrics.as_ref())
            .map(|file| (file.equivalent, file.calls, file.active_seconds))
            .reduce(|sum, next| (sum.0 + next.0, sum.1 + next.1, sum.2 + next.2));
        Self {
            measured,
            record_seconds: own().map(|task| task.record_seconds).sum(),
            rejections: record.rejections(),
            id: record.id,
            title: record.title,
            tasks: record.tasks,
        }
    }

    fn text(&self) -> String {
        let cost = match self.measured {
            Some((equivalent, calls, active)) => format!(
                "tokens equivalentes {equivalent}{SEPARATOR}chamadas {calls}{SEPARATOR}tempo ativo {active} s"
            ),
            None => format!(
                "tokens equivalentes {NO_DATA}{SEPARATOR}chamadas {NO_DATA}{SEPARATOR}tempo pelo registro {} s",
                self.record_seconds
            ),
        };
        format!(
            "  história {} ({}): tarefas {}{SEPARATOR}{cost}{SEPARATOR}recusas {}",
            self.id,
            self.title,
            self.tasks.join(", "),
            self.rejections
        )
    }

    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "tasks": self.tasks,
            "equivalent": self.measured.map(|measured| measured.0),
            "calls": self.measured.map(|measured| measured.1),
            "active_seconds": self.measured.map(|measured| measured.2),
            "record_seconds": self.record_seconds,
            "rejections": self.rejections,
        })
    }
}

/// As histórias da spec em andamento ou arquivada, na ordem do mapa.
pub(super) fn of(harness: &Harness, spec_id: &str, tasks: &[TaskLine]) -> Result<Vec<StoryLine>> {
    let records = store::load(&tasks_dir(harness, spec_id)?)?;
    let lines = records.into_iter();
    Ok(lines.map(|record| StoryLine::new(record, tasks)).collect())
}

fn tasks_dir(harness: &Harness, spec_id: &str) -> Result<PathBuf> {
    let active = harness.path("tasks")?.join(spec_id);
    if active.is_dir() {
        return Ok(active);
    }
    Ok(harness.path("archive")?.join(spec_id).join("tasks"))
}

pub(super) fn text_lines(stories: &[StoryLine]) -> Vec<String> {
    stories.iter().map(StoryLine::text).collect()
}

/// Sem histórias, a chave não aparece: o JSON da spec sem elas segue como era (RNF-03).
pub(super) fn add_json(spec: &mut Value, stories: &[StoryLine]) {
    if !stories.is_empty() {
        spec["stories"] = stories.iter().map(StoryLine::json).collect();
    }
}
