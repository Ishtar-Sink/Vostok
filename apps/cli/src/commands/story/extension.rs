//! O mapa do plano de extensão: cada tarefa nova vai a uma história nova ou a uma já criada e ainda não
//! aceita (SPEC-115, RF-25 e RN-12).

use std::path::Path;

use anyhow::Result;

use crate::commands::plan::{frontmatter_put, plan_tasks, PlanTask, Workspace};

use super::plan_map::{self, Criterion, Story};
use super::store::{self, Record};
use super::validate::{self, front_value, SPEC_KEY};

/// Grava no plano o ID da primeira história nova; na spec sem histórias, devolve o plano como veio.
pub(crate) fn stamp(workspace: &Workspace, spec_id: &str, content: String) -> Result<String> {
    let records = store::load(&workspace.tasks_dir(spec_id)?)?;
    if records.is_empty() {
        return Ok(content);
    }
    let first = plan_map::story_id(store::next_number(&records));
    frontmatter_put(&content, store::FIRST_STORY, &first)
}

/// O mapa do plano de extensão e o que ele encontra na pasta das tarefas.
struct Map {
    /// Histórias criadas antes deste plano.
    known: Vec<Record>,
    rows: Vec<Story>,
    first_new: usize,
}

impl Map {
    fn record(&self, id: &str) -> Option<&Record> {
        self.known.iter().find(|record| record.id == id)
    }

    /// As linhas de histórias já criadas, com o registro de cada uma.
    fn known_rows(&self) -> impl Iterator<Item = (&Story, &Record)> {
        let rows = self.rows.iter();
        rows.filter_map(|row| Some((row, self.record(&row.id)?)))
    }
}

/// Problemas do mapa no `plan validate` de um plano de extensão.
pub(crate) fn errors(workspace: &Workspace, plan: &str, spec: &Path) -> Result<Vec<String>> {
    let spec_id = front_value(plan, SPEC_KEY);
    let records = store::load(&workspace.tasks_dir(&spec_id)?)?;
    let rows = plan_map::rows(plan);
    if records.is_empty() {
        let refusal = format!(
            "a spec {spec_id} não tem histórias; o plano de extensão não recebe a seção \"{}\"",
            plan_map::HEADING
        );
        return Ok(rows.map(|_| refusal).into_iter().collect());
    }
    let first_new = store::first_new(plan, &records);
    let Some(rows) = rows else {
        return Ok(vec![missing_map(first_new)]);
    };
    let malformed = plan_map::malformed(plan);
    if !malformed.is_empty() {
        return Ok(malformed);
    }
    let map = Map {
        known: store::created_before(first_new, records),
        rows,
        first_new,
    };
    let mut errors = row_errors(&map, plan);
    errors.extend(content_errors(workspace, &map, plan, spec)?);
    errors.extend(validate::stale_depends(plan, &map.rows));
    Ok(errors)
}

fn missing_map(first_new: usize) -> String {
    format!(
        "o plano de extensão de uma spec com histórias precisa da seção \"{}\": leve cada tarefa nova a uma história nova (a partir de {}) ou ainda não aceita",
        plan_map::HEADING,
        plan_map::story_id(first_new)
    )
}

/// Regras que olham só as linhas do mapa e as histórias já criadas.
fn row_errors(map: &Map, plan: &str) -> Vec<String> {
    let mut errors = validate::task_errors(&map.rows, &new_tasks(plan));
    errors.extend(order_errors(map));
    errors.extend(accepted_errors(map));
    errors.extend(changed_errors(map));
    errors
}

fn new_tasks(plan: &str) -> Vec<PlanTask> {
    plan_tasks(plan, &Default::default())
}

/// Primeiro as já criadas, na ordem dos IDs; depois as novas, numeradas em seguida.
fn order_errors(map: &Map) -> Vec<String> {
    let mut errors = Vec::new();
    let mut last_known = 0;
    let mut next = map.first_new;
    for (position, row) in (1..).zip(&map.rows) {
        if map.record(&row.id).is_some() {
            let number = store::number(&row.id).unwrap_or(0);
            if next > map.first_new || number <= last_known {
                errors.push(format!(
                    "{}: história já criada vem antes das novas, na ordem dos IDs",
                    row.id
                ));
            }
            last_known = number;
            continue;
        }
        let expected = plan_map::story_id(next);
        if row.id != expected {
            errors.push(validate::out_of_sequence(position, &row.id, &expected));
        }
        next += 1;
    }
    errors
}

fn accepted_errors(map: &Map) -> Vec<String> {
    let accepted = map.known_rows().filter(|(_, record)| record.accepted);
    accepted
        .map(|(row, _)| {
            format!(
                "{}: já aceita; leve {} a uma história nova (a partir de {})",
                row.id,
                row.tasks.join(", "),
                plan_map::story_id(map.first_new)
            )
        })
        .collect()
}

/// A extensão só acrescenta tarefas e critérios: o título e o valor ficam os do arquivo.
fn changed_errors(map: &Map) -> Vec<String> {
    let mut errors = Vec::new();
    for (row, record) in map.known_rows() {
        let fields = [
            ("título", &row.title, &record.title),
            ("valor", &row.value, &record.value),
        ];
        for (name, given, current) in fields {
            if !validate::is_blank(given) && given != current {
                errors.push(format!(
                    "{}: {name} de história já criada não muda na extensão; deixe -",
                    row.id
                ));
            }
        }
    }
    errors
}

/// Textos, critérios e esperas, com as tarefas já criadas somadas às do plano.
fn content_errors(
    workspace: &Workspace,
    map: &Map,
    plan: &str,
    spec: &Path,
) -> Result<Vec<String>> {
    let criteria = plan_map::criteria(plan);
    let is_new = |row: &&Story| map.record(&row.id).is_none();
    let new: Vec<Story> = map.rows.iter().filter(is_new).cloned().collect();
    let mut errors = validate::blank_errors(&new);
    errors.extend(validate::incomplete_stories(&new, &criteria));
    errors.extend(incomplete_criteria(map, &criteria));
    let tasks = all_tasks(workspace, plan)?;
    let stories = store::merged(&map.known, map.rows.clone());
    let shown = shown(&stories, &map.rows);
    let spec_ids = workspace.spec_ids(spec)?;
    for criterion in &criteria {
        errors.extend(validate::test_errors(criterion, &shown, &tasks, &spec_ids));
    }
    errors.extend(validate::later_waits(&stories, &tasks));
    Ok(errors)
}

fn shown(stories: &[Story], rows: &[Story]) -> Vec<Story> {
    let in_map = |story: &&Story| rows.iter().any(|row| row.id == story.id);
    stories.iter().filter(in_map).cloned().collect()
}

/// As histórias do mapa com todas as tarefas delas, as já criadas e as do plano.
pub(super) fn whole_stories(
    workspace: &Workspace,
    plan: &str,
    rows: Vec<Story>,
) -> Result<Vec<Story>> {
    let records = store::load(&workspace.tasks_dir(&front_value(plan, SPEC_KEY))?)?;
    let known = store::created_before(store::first_new(plan, &records), records);
    Ok(shown(&store::merged(&known, rows.clone()), &rows))
}

fn incomplete_criteria(map: &Map, criteria: &[Criterion]) -> Vec<String> {
    criteria
        .iter()
        .filter(|criterion| map.record(&criterion.story).is_some())
        .filter(|criterion| !validate::is_complete(criterion))
        .map(|criterion| {
            format!(
                "{}: critério incompleto na extensão; complete-o ou apague a linha",
                criterion.story
            )
        })
        .collect()
}

/// As tarefas do plano e, só com o ID e a cobertura, as já criadas.
fn all_tasks(workspace: &Workspace, plan: &str) -> Result<Vec<PlanTask>> {
    let mut tasks = new_tasks(plan);
    for existing in workspace.existing_tasks(&front_value(plan, SPEC_KEY))? {
        if tasks.iter().all(|task| task.id != existing.id) {
            let mut task = PlanTask::default();
            task.id = existing.id;
            task.covers = existing.covers.join(", ");
            tasks.push(task);
        }
    }
    Ok(tasks)
}
