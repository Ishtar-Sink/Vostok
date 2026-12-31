//! Dependências das tarefas do plano e ondas numeradas história por história (SPEC-115, RF-08).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::commands::plan::{id_list, plan_tasks, waves};

use super::plan_map;

/// Cada tarefa do plano com os IDs de "Dependências".
pub(crate) fn depends_of(plan: &str) -> Vec<(String, Vec<String>)> {
    plan_tasks(plan, &HashMap::new())
        .into_iter()
        .map(|task| {
            let depends = id_list(&task.depends);
            (task.id, depends)
        })
        .collect()
}

/// Ondas das tarefas do plano: por história quando ele tem o mapa, senão só pelas dependências.
pub(crate) fn of(plan: &str, tasks: &[(String, Vec<String>)]) -> BTreeMap<String, usize> {
    by_story(&plan_map::groups(plan), tasks)
}

/// Cada história começa depois da última onda da anterior e conta só as dependências entre as tarefas
/// dela. A tarefa fora do mapa fica num último grupo.
pub(crate) fn by_story(
    groups: &[Vec<String>],
    tasks: &[(String, Vec<String>)],
) -> BTreeMap<String, usize> {
    if groups.is_empty() {
        return waves(tasks);
    }
    let mapped: HashSet<&String> = groups.iter().flatten().collect();
    let outside: Vec<String> = tasks
        .iter()
        .map(|(id, _)| id)
        .filter(|id| !mapped.contains(id))
        .cloned()
        .collect();
    let mut result = BTreeMap::new();
    for group in groups.iter().chain([&outside]) {
        let offset = result.values().max().copied().unwrap_or(0);
        for (id, wave) in waves(&inside(group, tasks)) {
            result.entry(id).or_insert(wave + offset);
        }
    }
    result
}

/// As tarefas do grupo, só com as dependências de dentro dele.
fn inside(group: &[String], tasks: &[(String, Vec<String>)]) -> Vec<(String, Vec<String>)> {
    tasks
        .iter()
        .filter(|(id, _)| group.contains(id))
        .map(|(id, depends)| {
            let own = depends.iter().filter(|other| group.contains(other));
            (id.clone(), own.cloned().collect())
        })
        .collect()
}
