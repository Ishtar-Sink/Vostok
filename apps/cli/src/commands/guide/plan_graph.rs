//! Grafo do plano de tarefas: histórias, dependências, ondas, arquivos em comum, IDs sem tarefa e ciclos
//! (SPEC-113, RF-12). Só leitura.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use anyhow::Result;
use serde_json::{json, Value};

use crate::commands::guide::report::Report;
use crate::commands::guide::{joined_or_dash, QUERY_DONE};
use crate::commands::plan::{
    id_list, plan_tasks, plan_waves, task_components, PlanTask, Workspace,
};
use crate::commands::story::plan_map::{self, Story};
use crate::harness::Harness;

struct Graph {
    stories: Vec<Story>,
    tasks: Vec<PlanTask>,
    waves: BTreeMap<String, usize>,
    shared: Vec<(usize, String, Vec<String>)>,
    uncovered: Vec<String>,
    cycles: Vec<Vec<String>>,
}

pub(crate) fn report(harness: &Harness, spec_id: &str) -> Result<Report> {
    let workspace = Workspace::new(harness.clone());
    let missing = Workspace::missing_plan_for_planning(spec_id);
    let plan = fs::read_to_string(workspace.existing_plan(spec_id, missing)?)?;
    let graph = Graph::of(&workspace, &plan, &workspace.find_spec(spec_id)?)?;
    let mut report = Report::new(QUERY_DONE).field("tarefas", graph.tasks_json());
    if !graph.stories.is_empty() {
        report = report.field("historias", graph.stories_json());
    }
    let report = report
        .field("arquivos_em_comum", graph.shared_json())
        .field("sem_cobertura", graph.uncovered.clone())
        .field("ciclos", graph.cycles.clone());
    Ok(graph.lines(spec_id).into_iter().fold(report, Report::line))
}

impl Graph {
    fn of(workspace: &Workspace, plan: &str, spec: &Path) -> Result<Self> {
        let tasks = plan_tasks(plan, &HashMap::new());
        let waves = plan_waves(plan);
        let required = match workspace.extension_of(plan)? {
            Some(extension) => extension.cover_ids,
            None => workspace.spec_ids(spec)?,
        };
        let covered: BTreeSet<String> = tasks
            .iter()
            .flat_map(|task| id_list(&task.covers))
            .collect();
        let depends = tasks
            .iter()
            .map(|task| (task.id.clone(), id_list(&task.depends)))
            .collect();
        Ok(Self {
            stories: plan_map::rows(plan).unwrap_or_default(),
            shared: shared_files(&waves, &task_components(plan)),
            uncovered: required
                .into_iter()
                .filter(|id| !covered.contains(id))
                .collect(),
            cycles: cycles(&depends),
            tasks,
            waves,
        })
    }

    fn tasks_json(&self) -> Vec<Value> {
        self.tasks
            .iter()
            .map(|task| {
                let mut entry = json!({
                    "id": task.id,
                    "titulo": task.title,
                    "depende_de": id_list(&task.depends),
                    "fecha_depois_de": id_list(&task.closes),
                    "onda": self.waves.get(&task.id),
                    "cobre": id_list(&task.covers),
                });
                if let Some(story) = self.story_of(&task.id) {
                    entry["historia"] = json!(story);
                }
                entry
            })
            .collect()
    }

    fn story_of(&self, task: &str) -> Option<&str> {
        let holds = |story: &&Story| story.tasks.iter().any(|id| id == task);
        self.stories
            .iter()
            .find(holds)
            .map(|story| story.id.as_str())
    }

    fn stories_json(&self) -> Vec<Value> {
        self.stories
            .iter()
            .map(|story| {
                json!({
                    "id": story.id,
                    "titulo": story.title,
                    "tarefas": story.tasks,
                    "depende_de": id_list(&story.depends),
                })
            })
            .collect()
    }

    /// A lista das histórias; sem elas, nenhuma linha.
    fn story_lines(&self) -> Vec<String> {
        if self.stories.is_empty() {
            return Vec::new();
        }
        let line = |story: &Story| {
            format!(
                "- {}: {}; tarefas {}; depende de {}",
                story.id,
                story.title,
                joined_or_dash(&story.tasks),
                story.depends
            )
        };
        let mut lines = vec!["Histórias:".to_string()];
        lines.extend(self.stories.iter().map(line));
        lines
    }

    fn shared_json(&self) -> Vec<Value> {
        self.shared
            .iter()
            .map(|(wave, path, tasks)| json!({"onda": wave, "caminho": path, "tarefas": tasks}))
            .collect()
    }

    fn lines(&self, spec_id: &str) -> Vec<String> {
        let mut lines = vec![format!("Grafo do plano de {spec_id}:")];
        lines.extend(self.tasks.iter().map(|task| self.task_line(task)));
        lines.extend(self.story_lines());
        lines.push("Arquivos em comum por onda:".to_string());
        lines.extend(items_or_none(self.shared.iter().map(
            |(wave, path, tasks)| format!("- onda {wave}: `{path}` ({})", tasks.join(", ")),
        )));
        lines.push(format!("Sem tarefa: {}", joined_or_dash(&self.uncovered)));
        lines.push("Ciclos:".to_string());
        lines.extend(items_or_none(
            self.cycles
                .iter()
                .map(|cycle| format!("- {}", cycle.join(", "))),
        ));
        lines
    }

    fn task_line(&self, task: &PlanTask) -> String {
        let wave = self.waves.get(&task.id);
        let story = self.story_of(&task.id);
        let story = story.map_or(String::new(), |id| format!("; história {id}"));
        format!(
            "- {} (onda {}): {}; depende de {}; fecha depois de {}; cobre {}{story}",
            task.id,
            wave.map_or("-".to_string(), usize::to_string),
            task.title,
            joined_or_dash(&id_list(&task.depends)),
            joined_or_dash(&id_list(&task.closes)),
            joined_or_dash(&id_list(&task.covers)),
        )
    }
}

fn items_or_none(items: impl Iterator<Item = String>) -> Vec<String> {
    let items: Vec<String> = items.collect();
    if items.is_empty() {
        return vec!["- nenhum".to_string()];
    }
    items
}

/// Grupos de tarefas que dependem umas das outras em círculo. Quem só depende de um ciclo não
/// entra nele.
fn cycles(depends: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    let reached: BTreeMap<&String, BTreeSet<&String>> = depends
        .keys()
        .map(|id| (id, reachable(depends, id)))
        .collect();
    let groups: BTreeSet<Vec<String>> = reached
        .iter()
        .filter(|(id, reach)| reach.contains(*id))
        .map(|(id, reach)| {
            let mutual = reach.iter().filter(|other| reached[**other].contains(*id));
            mutual.map(|other| other.to_string()).collect()
        })
        .collect();
    groups.into_iter().collect()
}

/// Tarefas do plano que `start` alcança pelas dependências, direta ou indiretamente.
fn reachable<'a>(
    depends: &'a BTreeMap<String, Vec<String>>,
    start: &String,
) -> BTreeSet<&'a String> {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<&String> = depends[start].iter().collect();
    while let Some(id) = pending.pop() {
        let Some((id, next)) = depends.get_key_value(id) else {
            continue;
        };
        if seen.insert(id) {
            pending.extend(next);
        }
    }
    seen
}

/// `(onda, caminho, tarefas)` dos caminhos que duas ou mais tarefas da mesma onda assumem.
pub(crate) fn shared_files(
    waves: &BTreeMap<String, usize>,
    components: &BTreeMap<String, Vec<String>>,
) -> Vec<(usize, String, Vec<String>)> {
    let mut grouped: BTreeMap<(usize, String), Vec<String>> = BTreeMap::new();
    for (id, paths) in components {
        let Some(&wave) = waves.get(id) else { continue };
        for path in paths {
            grouped
                .entry((wave, path.clone()))
                .or_default()
                .push(id.clone());
        }
    }
    grouped
        .into_iter()
        .filter(|(_, tasks)| tasks.len() >= 2)
        .map(|((wave, path), tasks)| (wave, path, tasks))
        .collect()
}
