//! Dependências das tarefas do plano e ondas numeradas história por história (SPEC-115, RF-08).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;

use crate::commands::plan::{id_list, plan_tasks, waves};

use super::{plan_map, store};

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

/// Ondas das tarefas já criadas na pasta da spec.
pub(crate) fn of_tasks(
    dir: &Path,
    tasks: &[(String, Vec<String>)],
) -> Result<BTreeMap<String, usize>> {
    Ok(by_story(&groups_of(dir)?, tasks))
}

/// As tarefas de cada história criada, na ordem do mapa.
pub(crate) fn groups_of(dir: &Path) -> Result<Vec<Vec<String>>> {
    let records = store::load(dir)?;
    Ok(records.into_iter().map(|record| record.tasks).collect())
}

/// Ondas depois de uma mudança de dependência. `started` traz a onda gravada das tarefas que já
/// começaram: a história que cairia numa delas vai para depois da maior, para não se misturarem.
pub(crate) fn recomputed(
    groups: &[Vec<String>],
    tasks: &[(String, Vec<String>)],
    started: &BTreeMap<String, usize>,
) -> BTreeMap<String, usize> {
    let mut result = by_story(groups, tasks);
    let numbers = result.values().chain(started.values());
    let mut highest = numbers.max().copied().unwrap_or(0);
    for group in groups {
        let taken: BTreeSet<usize> = started
            .iter()
            .filter(|(id, _)| !group.contains(id))
            .map(|(_, wave)| *wave)
            .collect();
        let parked = group.iter().filter(|id| !started.contains_key(*id));
        let own: BTreeSet<usize> = parked.filter_map(|id| result.get(id).copied()).collect();
        if own.is_disjoint(&taken) {
            continue;
        }
        let moved: BTreeMap<usize, usize> = own.iter().copied().zip(highest + 1..).collect();
        highest += moved.len();
        for id in group.iter().filter(|id| !started.contains_key(*id)) {
            if let Some(wave) = result.get_mut(id) {
                *wave = moved.get(wave).copied().unwrap_or(*wave);
            }
        }
    }
    result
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
