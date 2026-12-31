//! O que uma reabertura mudou e o que ela deixou como estava, para dizer ao usuário (SPEC-110, RF-24;
//! SPEC-115, RF-22).

use anyhow::Result;

use crate::commands::finalize::CONTENT_FILE;
use crate::commands::quick::task_ref::{folder_of, is_quick_id};
use crate::commands::story::state::{Board, State};
use crate::commands::task::{status_of, task_entries, task_id_of, TaskDoc, Tasks};
use crate::commands::task_detail::dependencies_of;
use crate::support::frontmatter_get;

use super::reopen::spec_of_task;

/// Status das tarefas, da spec e da história antes de uma decisão.
pub(crate) struct Before {
    spec: String,
    /// ID e status de cada tarefa.
    tasks: Vec<(String, String)>,
    spec_status: Option<String>,
    /// A história das tarefas, se ela estava aceita.
    accepted: Option<String>,
}

fn current_spec_status(tasks: &Tasks, spec: &str) -> Result<Option<String>> {
    let file = spec_of_task(&tasks.harness, spec)?;
    file.map(|file| frontmatter_get(&file, "status"))
        .transpose()
}

/// A história aceita de uma das tarefas; só a tarefa concluída de uma história faz o quadro ser lido.
fn accepted_story(tasks: &Tasks, spec: &str, ids: &[String]) -> Result<Option<String>> {
    let in_story = |id: &&String| {
        let folder = folder_of(&tasks.tasks_root, spec, id);
        let story = TaskDoc::at(&folder).get("story").unwrap_or_default();
        status_of(&folder) == tasks.status.done && !story.trim().is_empty()
    };
    if !ids.iter().any(|id| in_story(&id)) {
        return Ok(None);
    }
    let board = Board::read(tasks, spec)?;
    let stories = board.iter().flat_map(|board| &board.stories);
    let mut accepted = stories.filter(|story| story.state == State::Accepted);
    let found = accepted.find(|story| story.members.iter().any(|member| ids.contains(&member.id)));
    Ok(found.map(|story| story.record.id.clone()))
}

impl Before {
    pub(crate) fn of(tasks: &Tasks, spec: &str, ids: &[String]) -> Result<Self> {
        let status = |id: &String| {
            let folder = folder_of(&tasks.tasks_root, spec, id);
            (id.clone(), status_of(&folder))
        };
        Ok(Before {
            spec: spec.to_string(),
            tasks: ids.iter().map(status).collect(),
            spec_status: current_spec_status(tasks, spec)?,
            accepted: accepted_story(tasks, spec, ids)?,
        })
    }

    /// O que a reabertura mudou e o que ela deixou como estava; vazio sem reabertura.
    pub(crate) fn changes(&self, tasks: &Tasks) -> Result<Vec<String>> {
        let mut lines = Vec::new();
        let mut reopened = Vec::new();
        for (id, before) in &self.tasks {
            let now = status_of(&folder_of(&tasks.tasks_root, &self.spec, id));
            if *before == tasks.status.done && now != *before {
                lines.push(format!("{id} reaberta: '{before}' passou a '{now}'."));
                reopened.push(id.clone());
            }
        }
        if reopened.is_empty() {
            return Ok(lines);
        }
        lines.extend(self.spec_line(tasks)?);
        lines.extend(self.story_lines(tasks)?);
        let started = self.started_dependents(tasks, &reopened)?;
        if !started.is_empty() {
            lines.push(format!(
                "Dependentes já começadas, sem mudança: {}.",
                started.join(", ")
            ));
        }
        lines.extend(self.content_line(tasks)?);
        Ok(lines)
    }

    fn spec_line(&self, tasks: &Tasks) -> Result<Option<String>> {
        let now = current_spec_status(tasks, &self.spec)?;
        Ok(match (&self.spec_status, &now) {
            (Some(before), Some(after)) if before != after => {
                Some(format!("{} voltou de '{before}' a '{after}'.", self.spec))
            }
            _ => None,
        })
    }

    /// O aceite que caiu e as histórias que já tinham começado por causa dele.
    fn story_lines(&self, tasks: &Tasks) -> Result<Vec<String>> {
        let Some(id) = &self.accepted else {
            return Ok(Vec::new());
        };
        let Some(board) = Board::read(tasks, &self.spec)? else {
            return Ok(Vec::new());
        };
        if board
            .find(id)
            .is_none_or(|story| story.state == State::Accepted)
        {
            return Ok(Vec::new());
        }
        let mut lines = vec![format!(
            "Aceite de {}/{id} anulado: a história pede um novo aceite.",
            self.spec
        )];
        let started = board.started_dependents(id);
        if !started.is_empty() {
            let names = started
                .iter()
                .map(|story| format!("{} ({})", story.record.id, story.state.label()));
            let names = names.collect::<Vec<_>>().join(", ");
            lines.push(format!("Histórias dependentes já começadas: {names}; terminam as tarefas em curso e não começam outras até o novo aceite."));
        }
        Ok(lines)
    }

    fn started_dependents(&self, tasks: &Tasks, reopened: &[String]) -> Result<Vec<String>> {
        if is_quick_id(&self.spec) {
            return Ok(Vec::new());
        }
        let known = &tasks.status;
        let not_started = [&known.pending, &known.approved, &known.cancelled];
        let mut found = Vec::new();
        for file in task_entries(&tasks.tasks_root.join(&self.spec))? {
            let (id, status) = (task_id_of(&file), status_of(&file));
            let depends = dependencies_of(&file)
                .iter()
                .any(|on| reopened.contains(on));
            if depends && !reopened.contains(&id) && !not_started.contains(&&status) {
                found.push(format!("{id} ({status})"));
            }
        }
        Ok(found)
    }

    fn content_line(&self, tasks: &Tasks) -> Result<Option<String>> {
        let content = tasks.harness.path("finalize")?;
        let content = content.join(&self.spec).join(CONTENT_FILE);
        Ok(content.is_file().then(|| {
            format!(
                "O conteúdo da finalização ficou em {}; reveja-o antes de finalizar de novo.",
                content.display()
            )
        }))
    }
}
