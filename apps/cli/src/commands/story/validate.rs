//! Conferência do mapa de histórias do plano: quando ele é exigido, as regras e os avisos (SPEC-115,
//! RF-03, RF-05 e RF-06).

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;

use crate::commands::plan::{id_list, plan_tasks, PlanTask, Workspace};
use crate::commands::task::read;
use crate::support::{frontmatter_lines, markdown_section};

use super::plan_map::{Criterion, Story};
use super::{extension, limits, plan_map, waves};

/// Avisos que não recusam o plano: limite inválido na configuração e história acima do tamanho sugerido.
pub(crate) fn print_warnings(workspace: &Workspace, plan: &Path) -> Result<()> {
    let limits = limits(&workspace.harness);
    for warning in &limits.warnings {
        println!("Aviso: {warning}");
    }
    let plan = read(plan)?;
    let mut stories = plan_map::rows(&plan).unwrap_or_default();
    if workspace.extension_of(&plan)?.is_some() {
        stories = extension::whole_stories(workspace, &plan, stories)?;
    }
    for story in stories {
        let count = story.tasks.len();
        if count > limits.max_tasks as usize {
            println!(
                "Aviso: {}: {count} tarefas, acima do tamanho sugerido de {}",
                story.id, limits.max_tasks
            );
        }
    }
    Ok(())
}

const TASKS_HEADING: &str = "Tarefas";
const PROFILE_COLUMN: &str = "Perfil";
pub(super) const SPEC_KEY: &str = "spec";
const EMPTY: &str = "-";
/// Caso de teste, pergunta do estudo e conclusão da análise.
const TEST_PREFIXES: [&str; 3] = ["CT-", "PQ-", "S-"];

/// Problemas do mapa no `plan validate`.
pub(crate) fn errors(workspace: &Workspace, plan: &str, spec: &Path) -> Result<Vec<String>> {
    if workspace.extension_of(plan)?.is_some() {
        return extension::errors(workspace, plan, spec);
    }
    let Some(stories) = plan_map::rows(plan) else {
        return Ok(missing(workspace, plan)?.into_iter().collect());
    };
    let malformed = plan_map::malformed(plan);
    if !malformed.is_empty() {
        return Ok(malformed);
    }
    let tasks = plan_tasks(plan, &HashMap::new());
    let mut errors = task_errors(&stories, &tasks);
    errors.extend(sequence_errors(&stories));
    errors.extend(blank_errors(&stories));
    let criteria = plan_map::criteria(plan);
    errors.extend(incomplete_stories(&stories, &criteria));
    let spec_ids = workspace.spec_ids(spec)?;
    for criterion in &criteria {
        errors.extend(test_errors(criterion, &stories, &tasks, &spec_ids));
    }
    errors.extend(later_waits(&stories, &tasks));
    errors.extend(stale_depends(plan, &stories));
    Ok(errors)
}

/// O mapa que falta: só no plano atual, acima do limite e com as tarefas ainda por criar.
fn missing(workspace: &Workspace, plan: &str) -> Result<Option<String>> {
    let threshold = limits(&workspace.harness).threshold;
    let count = waves::depends_of(plan).len();
    if threshold == 0 || count <= threshold as usize || !has_profiles(plan) {
        return Ok(None);
    }
    let spec_id = front_value(plan, SPEC_KEY);
    if has_tasks(workspace, &spec_id)? {
        return Ok(None);
    }
    Ok(Some(format!(
        "o plano tem {count} tarefas, acima de {threshold}, e não tem a seção \"{}\"; crie-a com: vostok plan stories propose {spec_id}",
        plan_map::HEADING
    )))
}

/// Se as tarefas da spec já foram criadas: a spec sem histórias continua sem elas (RN-12).
pub(crate) fn has_tasks(workspace: &Workspace, spec_id: &str) -> Result<bool> {
    Ok(!spec_id.is_empty() && workspace.tasks_dir(spec_id)?.is_dir())
}

/// Se a tabela de tarefas tem a coluna dos perfis; os planos antigos têm a dos níveis.
fn has_profiles(plan: &str) -> bool {
    let tasks = markdown_section(plan, TASKS_HEADING).unwrap_or_default();
    let header = tasks.lines().find(|line| line.starts_with('|'));
    header.is_some_and(|line| line.split('|').any(|cell| cell.trim() == PROFILE_COLUMN))
}

/// Valor de uma chave do cabeçalho do plano, vazio sem ela.
pub(super) fn front_value(plan: &str, key: &str) -> String {
    let lines = frontmatter_lines(plan).unwrap_or_default();
    let start = format!("{key}:");
    let value = lines.iter().find_map(|line| line.strip_prefix(&start));
    value.unwrap_or_default().trim().to_string()
}

pub(super) fn stale_depends(plan: &str, stories: &[Story]) -> Vec<String> {
    let column = plan_map::depends_column(stories, &waves::depends_of(plan));
    stories
        .iter()
        .zip(column)
        .filter(|(story, expected)| story.depends != *expected)
        .map(|(story, _)| {
            format!(
                "\"Depende de\" da {} está desatualizado (execute vostok plan score)",
                story.id
            )
        })
        .collect()
}

pub(super) fn is_blank(text: &str) -> bool {
    text.is_empty() || text == EMPTY
}

fn holding<'a>(stories: &'a [Story], task: &str) -> Vec<&'a str> {
    stories
        .iter()
        .filter(|story| story.tasks.iter().any(|id| id == task))
        .map(|story| story.id.as_str())
        .collect()
}

/// Cada tarefa do plano em uma história, e só em uma.
pub(super) fn task_errors(stories: &[Story], tasks: &[PlanTask]) -> Vec<String> {
    let mut errors = Vec::new();
    for task in tasks {
        let found = holding(stories, &task.id);
        match found.len() {
            0 => errors.push(format!("{}: fora das histórias", task.id)),
            1 => {}
            _ => errors.push(format!(
                "{}: em mais de uma história ({})",
                task.id,
                found.join(", ")
            )),
        }
    }
    for story in stories {
        let is_known = |id: &&String| tasks.iter().any(|task| task.id == **id);
        let unknown = story.tasks.iter().filter(|id| !is_known(id));
        errors
            .extend(unknown.map(|id| format!("{}: cita {id}, que não existe no plano", story.id)));
    }
    errors
}

pub(super) fn out_of_sequence(position: usize, id: &str, expected: &str) -> String {
    format!(
        "IDs das histórias fora de sequência: a linha {position} tem \"{id}\" (esperado {expected})"
    )
}

fn sequence_errors(stories: &[Story]) -> Vec<String> {
    (1..)
        .zip(stories)
        .map(|(position, story)| (position, plan_map::story_id(position), story))
        .filter(|(_, expected, story)| story.id != *expected)
        .map(|(position, expected, story)| out_of_sequence(position, &story.id, &expected))
        .collect()
}

pub(super) fn blank_errors(stories: &[Story]) -> Vec<String> {
    let mut errors = Vec::new();
    for story in stories {
        for (name, text) in [("título", &story.title), ("valor", &story.value)] {
            if is_blank(text) {
                errors.push(format!("{}: {name} sem preencher", story.id));
            }
        }
    }
    errors
}

pub(super) fn is_complete(criterion: &Criterion) -> bool {
    let texts = [&criterion.given, &criterion.when, &criterion.then];
    !criterion.tests.is_empty() && texts.iter().all(|text| !is_blank(text))
}

pub(super) fn incomplete_stories(stories: &[Story], criteria: &[Criterion]) -> Vec<String> {
    let complete: Vec<&Criterion> = criteria
        .iter()
        .filter(|criterion| is_complete(criterion))
        .collect();
    stories
        .iter()
        .filter(|story| !complete.iter().any(|criterion| criterion.story == story.id))
        .map(|story| {
            format!(
                "{}: sem critério completo (Dado, Quando, Então e Testes) em \"{}\"",
                story.id,
                plan_map::CRITERIA_HEADING
            )
        })
        .collect()
}

/// O teste citado precisa existir na spec e ser coberto por uma tarefa da mesma história.
pub(super) fn test_errors(
    criterion: &Criterion,
    stories: &[Story],
    tasks: &[PlanTask],
    spec_ids: &[String],
) -> Vec<String> {
    let id = &criterion.story;
    let Some(story) = stories.iter().find(|story| story.id == *id) else {
        return vec![format!(
            "o critério cita a história {id}, que não está no mapa"
        )];
    };
    let covered: Vec<String> = tasks
        .iter()
        .filter(|task| story.tasks.contains(&task.id))
        .flat_map(|task| id_list(&task.covers))
        .collect();
    let problem = |test: &String| {
        if !TEST_PREFIXES.iter().any(|prefix| test.starts_with(prefix)) {
            return Some(format!(
                "{id}: \"{test}\" não é um teste; cite CT, PQ ou S da spec"
            ));
        }
        if !spec_ids.contains(test) {
            return Some(format!(
                "{id}: o teste {test} do critério não existe na spec"
            ));
        }
        (!covered.contains(test)).then(|| {
            format!("{id}: o teste {test} do critério não é coberto por tarefa da história")
        })
    };
    criterion.tests.iter().filter_map(problem).collect()
}

/// Uma história nunca espera outra que vem depois dela no mapa.
pub(super) fn later_waits(stories: &[Story], tasks: &[PlanTask]) -> Vec<String> {
    let place = |task: &str| {
        let mut stories = stories.iter();
        stories.position(|story| story.tasks.iter().any(|id| id == task))
    };
    let mut errors = Vec::new();
    for task in tasks {
        let Some(own) = place(&task.id) else {
            continue;
        };
        for (verb, cell) in [
            ("depende de", &task.depends),
            ("fecha depois de", &task.closes),
        ] {
            for other in id_list(cell) {
                let Some(later) = place(&other).filter(|place| *place > own) else {
                    continue;
                };
                errors.push(format!(
                    "{} ({}) {verb} {other} ({}), de uma história posterior",
                    task.id, stories[own].id, stories[later].id
                ));
            }
        }
    }
    errors
}
