//! Os avais que terminaram no destino e voltam quando uma tarefa é reaberta (SPEC-110, RF-24; SPEC-115,
//! CB-30).

use anyhow::{anyhow, Result};

use super::reopen::{SpecCopy, TaskCopy};
use crate::commands::autonomy::conduct::recorded_end;
use crate::commands::autonomy::record::{Record, Target};
use crate::commands::autonomy::store::{self, Pending, Write};
use crate::commands::autonomy::{level_spec, level_task};
use crate::commands::task::{status_of, TaskDoc, Tasks};
use crate::harness::Harness;
use crate::support::frontmatter_get;

/// Trecho do fim gravado quando a spec, a história ou a tarefa chega ao `ate`.
pub(crate) const REACHED_TEXT: &str = " chegou a ";

/// O aval terminou porque o item chegou ao destino. O projeto que saiu de `clear` ou mudou também grava
/// um fim, e esse não volta: seria um aval que o usuário não deu.
fn ended_at_destination(record: &Record) -> bool {
    recorded_end(Some(record)).is_some_and(|reason| reason.contains(REACHED_TEXT))
}

/// Os avais da spec, da história e das tarefas que terminaram e voltam a ter destino à frente. O do projeto não
/// grava o fim ao chegar ao destino, e segue ativo.
pub(super) fn ended_avals(
    tasks: &Tasks,
    spec: &str,
    task_copies: &[TaskCopy],
    spec_copy: Option<&SpecCopy>,
) -> Result<Vec<Record>> {
    let harness = &tasks.harness;
    let mut found = Vec::new();
    let mut revive = |target: Target, reached: &dyn Fn(&str) -> Result<bool>| -> Result<()> {
        let Some(mut record) = store::load(harness, &target)? else {
            return Ok(());
        };
        if ended_at_destination(&record) && !reached(&record.ate)? {
            record.reactivate();
            found.push(record);
        }
        Ok(())
    };
    if let Some(SpecCopy { copy, .. }) = spec_copy {
        let cycle = level_spec::cycle(harness)?;
        let status = frontmatter_get(copy, "status")?;
        // Spec fora do ciclo (cancelada) não tem destino à frente.
        if cycle.contains(&status) {
            revive(Target::Spec(spec.into()), &|ate| {
                level_spec::reached(&cycle, &status, ate)
            })?;
        }
    }
    let story = task_copies.first().and_then(|task| story_of(spec, task));
    if let Some(story) = story {
        // Com uma tarefa reaberta, a conclusão da história está sempre à frente.
        revive(story, &|_| Ok(false))?;
    }
    for task in task_copies {
        let target = Target::Task {
            spec: spec.into(),
            task: task.id.clone(),
        };
        let status = status_of(&task.copy);
        revive(target, &|ate| level_task::reached(harness, &status, ate))?;
    }
    Ok(found)
}

/// Põe o aval no texto já mudado do arquivo dele.
pub(super) fn add_aval(harness: &Harness, record: Record, files: &mut [Pending]) -> Result<()> {
    let path = store::location(harness, &record.target)?;
    let write = Write::Replace(record);
    let item = files
        .iter_mut()
        .find(|item| item.path == path)
        .ok_or_else(|| {
            anyhow!(
                "o aval de {} está fora dos arquivos da reabertura; nada foi gravado",
                write.record().target.id()
            )
        })?;
    item.updated = store::render(&path, &item.updated, &write)?;
    Ok(())
}

/// A história das tarefas reabertas, que é a mesma em todas.
fn story_of(spec: &str, task: &TaskCopy) -> Option<Target> {
    let story = TaskDoc::at(&task.copy).get("story").ok()?;
    let story = story.trim().to_string();
    let spec = spec.to_string();
    (!story.is_empty()).then_some(Target::Story { spec, story })
}
