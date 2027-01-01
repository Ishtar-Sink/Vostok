//! A história da tarefa nos briefings (SPEC-115, RF-15).

use anyhow::Result;

use crate::commands::task::Tasks;
use crate::harness::Harness;

use super::plan_map::Criterion;
use super::show::criterion_line;
use super::state::Board;

/// Título, valor e critérios da história da tarefa; `None` na tarefa sem história.
pub(crate) fn block(harness: &Harness, spec_id: &str, task: &str) -> Result<Option<String>> {
    let tasks = Tasks::new(harness.clone())?;
    let Some(board) = Board::read(&tasks, spec_id)? else {
        return Ok(None);
    };
    let has_task = |ids: &[String]| ids.iter().any(|id| id == task);
    let mut stories = board.stories.iter().map(|story| &story.record);
    let Some(record) = stories.find(|record| has_task(&record.tasks)) else {
        return Ok(None);
    };
    let mut lines = vec![
        format!("{}: {}", record.id, record.title),
        format!("Valor: {}", record.value),
    ];
    lines.extend((1..).zip(&record.criteria).map(with_tests));
    Ok(Some(lines.join("\n")))
}

pub(super) fn with_tests((position, criterion): (usize, &Criterion)) -> String {
    let line = criterion_line(position, criterion);
    if criterion.tests.is_empty() {
        return line;
    }
    format!("{line} ({})", criterion.tests.join(", "))
}
