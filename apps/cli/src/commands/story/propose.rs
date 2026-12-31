//! `vostok plan stories propose`: agrupa as tarefas do plano em histórias, sempre do mesmo jeito para o
//! mesmo plano (SPEC-115, RF-04 e RNF-04).

use std::collections::{HashMap, HashSet};

use anyhow::{bail, Result};
use clap::Subcommand;

use crate::commands::plan::{frontmatter_put, id_list, plan_tasks, utc_now, Workspace};
use crate::commands::task::read;

use super::{limits, plan_map, validate};

const TEST_PREFIX: &str = "CT-";

#[derive(Debug, Subcommand)]
pub enum StoriesCommand {
    /// Agrupa as tarefas do plano em histórias e escreve a seção "Histórias".
    Propose {
        spec_id: String,
        /// Refaz a seção que o plano já tem.
        #[arg(long)]
        replace: bool,
    },
}

pub(crate) fn run(workspace: &Workspace, command: StoriesCommand) -> Result<()> {
    let StoriesCommand::Propose { spec_id, replace } = command;
    let missing = Workspace::missing_plan_for_planning(&spec_id);
    let path = workspace.existing_plan(&spec_id, missing)?;
    let plan = read(&path)?;
    if workspace.extension_of(&plan)?.is_some() {
        println!(
            "{spec_id}: o plano de extensão não recebe proposta de histórias; nada foi alterado"
        );
        return Ok(());
    }
    if validate::has_tasks(workspace, &spec_id)? {
        println!(
            "{spec_id}: as tarefas já foram criadas; o plano não recebe histórias e não mudou"
        );
        return Ok(());
    }
    let links = links_of(&plan);
    let limits = limits(&workspace.harness);
    if let Some(reason) = dismissal(links.len(), limits.threshold) {
        println!("{spec_id}: {reason}");
        return Ok(());
    }
    if plan_map::rows(&plan).is_some() && !replace {
        bail!(
            "o plano de {spec_id} já tem a seção \"{}\"; para refazê-la: vostok plan stories propose {spec_id} --replace",
            plan_map::HEADING
        );
    }
    let groups = group(&links, limits.max_tasks as usize);
    let content = plan_map::with_section(&plan, &plan_map::render(&groups));
    let content = frontmatter_put(&plan_map::with_depends(&content), "updated_at", &utc_now())?;
    crate::safe_write::write(&path, workspace.with_stored_hash(&content)?)?;
    println!(
        "Histórias propostas no plano de {spec_id}: {}",
        path.display()
    );
    for (position, tasks) in (1..).zip(&groups) {
        println!("- {}: {}", plan_map::story_id(position), tasks.join(", "));
    }
    validate::print_warnings(workspace, &path)?;
    println!("Próximo: preencher título, valor e critérios, ordenar as linhas por valor e rodar vostok plan score {spec_id}");
    Ok(())
}

/// Por que o plano fica sem histórias; `None` quando ele precisa delas.
fn dismissal(count: usize, threshold: u32) -> Option<String> {
    if threshold == 0 {
        return Some("histórias desligadas (story_threshold 0); o plano não mudou".to_string());
    }
    let tasks = if count == 1 { "tarefa" } else { "tarefas" };
    (count <= threshold as usize).then(|| {
        format!(
            "{count} {tasks}, até o limite de {threshold}: o plano dispensa histórias e não mudou"
        )
    })
}

/// O que liga uma tarefa às outras: as que ela espera e os casos de teste que cobre.
struct Link {
    id: String,
    depends: Vec<String>,
    closes: Vec<String>,
    tests: Vec<String>,
}

impl Link {
    fn waits(&self) -> impl Iterator<Item = &String> {
        self.depends.iter().chain(&self.closes)
    }
}

fn links_of(plan: &str) -> Vec<Link> {
    plan_tasks(plan, &HashMap::new())
        .into_iter()
        .map(|task| Link {
            depends: id_list(&task.depends),
            closes: id_list(&task.closes),
            tests: id_list(&task.covers)
                .into_iter()
                .filter(|id| id.starts_with(TEST_PREFIX))
                .collect(),
            id: task.id,
        })
        .collect()
}

fn group(links: &[Link], max_tasks: usize) -> Vec<Vec<String>> {
    let mut waiting = units(links);
    let mut stories: Vec<Vec<&Link>> = Vec::new();
    while !waiting.is_empty() {
        let unit = waiting.remove(next_unit(&waiting));
        match host(&stories, &unit, max_tasks) {
            Some(index) => stories[index].extend(unit),
            None => stories.push(unit),
        }
    }
    let ids = |story: Vec<&Link>| story.iter().map(|link| link.id.clone()).collect();
    stories.into_iter().map(ids).collect()
}

/// Tarefas que se esperam mutuamente ficam juntas; as demais, sozinhas. Tudo na ordem dos IDs.
fn units(links: &[Link]) -> Vec<Vec<&Link>> {
    let reach: HashMap<&str, HashSet<&str>> = links
        .iter()
        .map(|link| (link.id.as_str(), reachable(links, link)))
        .collect();
    let mut sorted: Vec<&Link> = links.iter().collect();
    sorted.sort_by_key(|link| (link.id.len(), link.id.as_str()));
    let mut units: Vec<Vec<&Link>> = Vec::new();
    for link in sorted {
        let mutual = |unit: &&mut Vec<&Link>| {
            let first = unit[0].id.as_str();
            reach[first].contains(link.id.as_str()) && reach[link.id.as_str()].contains(first)
        };
        match units.iter_mut().find(mutual) {
            Some(unit) => unit.push(link),
            None => units.push(vec![link]),
        }
    }
    units
}

/// IDs que a tarefa espera, direta ou indiretamente.
fn reachable<'a>(links: &'a [Link], from: &'a Link) -> HashSet<&'a str> {
    let mut found = HashSet::new();
    let mut pending = vec![from];
    while let Some(link) = pending.pop() {
        for id in link.waits() {
            if found.insert(id.as_str()) {
                pending.extend(links.iter().find(|other| other.id == *id));
            }
        }
    }
    found
}

/// O primeiro grupo que não espera nenhum outro da fila; a fila está na ordem dos IDs.
fn next_unit(waiting: &[Vec<&Link>]) -> usize {
    let is_free = |unit: &Vec<&Link>| {
        let others = waiting.iter().flatten().filter(|link| !has(unit, &link.id));
        let blockers: HashSet<&String> = others.map(|link| &link.id).collect();
        !unit
            .iter()
            .flat_map(|link| link.waits())
            .any(|id| blockers.contains(id))
    };
    waiting.iter().position(is_free).unwrap_or(0)
}

fn has(tasks: &[&Link], id: &str) -> bool {
    tasks.iter().any(|link| link.id == id)
}

/// A história mais recente ligada ao grupo, com espaço e sem deixar o que ele espera para depois.
fn host(stories: &[Vec<&Link>], unit: &[&Link], max_tasks: usize) -> Option<usize> {
    let waits = |story: &Vec<&Link>| {
        let mut ids = unit.iter().flat_map(|link| link.waits());
        ids.any(|id| has(story, id))
    };
    let linked = |story: &Vec<&Link>| {
        let depends = unit.iter().flat_map(|link| &link.depends);
        let shares = |test: &String| story.iter().any(|link| link.tests.contains(test));
        depends.into_iter().any(|id| has(story, id))
            || unit.iter().flat_map(|link| &link.tests).any(shares)
    };
    let first = stories.iter().rposition(waits).unwrap_or(0);
    (first..stories.len())
        .rev()
        .find(|index| linked(&stories[*index]) && stories[*index].len() + unit.len() <= max_tasks)
}
