use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};

use crate::changes::change_paths;
use crate::commands::story::turn::{Acceptance, Turn};
use crate::commands::story::waves::of_tasks;
use crate::commands::task::{
    is_spec_id, status_of, task_entries, task_id_of, waiting_of, TaskDoc, Tasks,
};
use crate::commands::task_detail::{dependencies_of, is_to_detail, open_dependencies};
use crate::commands::task_holds::file_hold;
use crate::harness::Harness;
use crate::models;
use crate::support::config_get;

pub(super) const SESSION: &str = "sessão";
pub(super) const SUBAGENT: &str = "subagente";
const NO_MODEL: &str = "-";
const REASON_DONE: &str = "concluída";
const REASON_CANCELLED: &str = "cancelada";
const REASON_TO_DETAIL: &str = "a detalhar";
const REASON_TO_APPROVE: &str = "aguarda aprovação";
const REASON_BLOCKED: &str = "bloqueada";
const REASON_STARTED: &str = "já iniciada";
const MIN_SUBAGENTS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OutKind {
    ToDetail,
    ToApprove,
    /// Parada, de uma história que não é a da vez.
    Story,
    Waiting,
    Started,
    Closed,
}

pub(super) struct Out {
    pub kind: OutKind,
    pub reason: String,
}

pub(super) struct Row {
    pub id: String,
    pub title: String,
    pub status: String,
    pub profile: String,
    pub model: String,
    pub paths: Vec<String>,
    pub out: Option<Out>,
}

pub(super) struct Group {
    pub tasks: Vec<String>,
    pub paths: Vec<String>,
}

pub(super) struct WavePlan {
    pub spec: String,
    pub wave: usize,
    pub next_wave: Option<usize>,
    pub rows: Vec<Row>,
    pub groups: Vec<Group>,
    pub subagents: Vec<String>,
    pub max_subagents: u32,
    pub accept: Option<Acceptance>,
}

/// Uma tarefa na escolha da onda.
struct Place {
    wave: usize,
    closed: bool,
    /// Aberta e livre para andar agora.
    moves: bool,
}

impl WavePlan {
    pub(super) fn ready(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.out.is_none())
    }

    pub(super) fn place(&self, id: &str) -> &'static str {
        if self.subagents.iter().any(|subagent| subagent == id) {
            SUBAGENT
        } else {
            SESSION
        }
    }
}

fn out(kind: OutKind, reason: impl Into<String>) -> Option<Out> {
    Some(Out {
        kind,
        reason: reason.into(),
    })
}

fn classify(tasks: &Tasks, turn: &Turn, file: &Path) -> Option<Out> {
    let id = task_id_of(file);
    let status = status_of(file);
    let known = &tasks.status;
    if known.closed(&status) {
        let reason = if status == known.done {
            REASON_DONE
        } else {
            REASON_CANCELLED
        };
        return out(OutKind::Closed, reason);
    }
    if let Some(reason) = turn.outside(&id).filter(|_| !turn.takes(&id)) {
        return out(OutKind::Story, reason);
    }
    if is_to_detail(file, &known.pending) {
        return out(OutKind::ToDetail, REASON_TO_DETAIL);
    }
    if status == known.pending {
        return out(OutKind::ToApprove, REASON_TO_APPROVE);
    }
    if status == known.blocked {
        let waiting = waiting_of(file);
        if waiting.is_empty() {
            return out(OutKind::Waiting, REASON_BLOCKED);
        }
        return out(
            OutKind::Waiting,
            format!("espera dependência {}", waiting.join(", ")),
        );
    }
    if status == known.approved {
        let open = open_dependencies(file.parent()?, file, &tasks.harness);
        if open.is_empty() {
            return None;
        }
        let listed: Vec<String> = open
            .iter()
            .map(|(id, status)| format!("{id} ({status})"))
            .collect();
        return out(OutKind::Waiting, format!("espera {}", listed.join(", ")));
    }
    let started = match turn.outside(&id) {
        Some(reason) => format!("{REASON_STARTED}; {reason}"),
        None => REASON_STARTED.to_string(),
    };
    out(OutKind::Started, started)
}

fn wave_of(file: &Path, computed: &BTreeMap<String, usize>) -> Option<usize> {
    let declared = TaskDoc::at(file)
        .get("wave")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok());
    declared.or_else(|| computed.get(&task_id_of(file)).copied())
}

fn computed_waves(dir: &Path, files: &[PathBuf]) -> Result<BTreeMap<String, usize>> {
    let graph: Vec<(String, Vec<String>)> = files
        .iter()
        .map(|file| (task_id_of(file), dependencies_of(file)))
        .collect();
    of_tasks(dir, &graph)
}

/// Onda de uma tarefa da spec: a gravada no estado ou a calculada pelas dependências.
pub(super) fn wave_of_task(tasks: &Tasks, spec: &str, task: &str) -> Result<usize> {
    let files = task_files(tasks, spec)?;
    let Some(file) = files.iter().find(|file| task_id_of(file) == task) else {
        bail!("a tarefa {task} não existe na {spec}");
    };
    let computed = computed_waves(&tasks.tasks_root.join(spec), &files)?;
    wave_of(file, &computed)
        .ok_or_else(|| anyhow!("não foi possível calcular a onda da {task} da {spec}; confira o depends_on das tarefas"))
}

fn find(parent: &mut [usize], mut node: usize) -> usize {
    while parent[node] != node {
        parent[node] = parent[parent[node]];
        node = parent[node];
    }
    node
}

fn shared_groups(ready: &[(String, Vec<String>)]) -> Vec<Group> {
    let mut parent: Vec<usize> = (0..ready.len()).collect();
    let mut owners: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, (_, paths)) in ready.iter().enumerate() {
        for path in paths {
            owners.entry(path.as_str()).or_default().push(index);
        }
    }
    for indexes in owners.values() {
        let root = find(&mut parent, indexes[0]);
        for &other in &indexes[1..] {
            let other_root = find(&mut parent, other);
            parent[other_root] = root;
        }
    }
    let mut components: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..ready.len() {
        let root = find(&mut parent, index);
        components.entry(root).or_default().push(index);
    }
    let mut groups: Vec<Group> = components
        .into_values()
        .filter(|members| members.len() > 1)
        .map(|members| group_of(ready, &members))
        .collect();
    groups.sort_by(|a, b| a.tasks[0].cmp(&b.tasks[0]));
    groups
}

fn group_of(ready: &[(String, Vec<String>)], members: &[usize]) -> Group {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for &member in members {
        let unique: BTreeSet<&str> = ready[member].1.iter().map(String::as_str).collect();
        for path in unique {
            *count.entry(path).or_default() += 1;
        }
    }
    Group {
        tasks: members
            .iter()
            .map(|&member| ready[member].0.clone())
            .collect(),
        paths: count
            .into_iter()
            .filter(|(_, owners)| *owners >= 2)
            .map(|(path, _)| path.to_string())
            .collect(),
    }
}

fn task_files(tasks: &Tasks, spec: &str) -> Result<Vec<PathBuf>> {
    let dir = tasks.tasks_root.join(spec);
    let files = if dir.is_dir() {
        task_entries(&dir)?
    } else {
        Vec::new()
    };
    let prefix = config_get(&tasks.harness.config_file("tasks.yml"), "id.prefix")?;
    let own = format!("{prefix}-");
    let files: Vec<_> = files
        .into_iter()
        .filter(|file| task_id_of(file).starts_with(&own))
        .collect();
    if files.is_empty() {
        bail!("a spec {spec} não tem tarefas em {}", dir.display());
    }
    Ok(files)
}

fn chosen_wave(spec: &str, requested: Option<u32>, found: &[Place]) -> Result<usize> {
    let all: BTreeSet<usize> = found.iter().map(|place| place.wave).collect();
    if let Some(number) = requested {
        let number = number as usize;
        if !all.contains(&number) {
            let listed: Vec<String> = all.iter().map(usize::to_string).collect();
            bail!(
                "a onda {number} não existe na {spec}; ondas: {}",
                listed.join(", ")
            );
        }
        return Ok(number);
    }
    let last = || all.iter().next_back().copied().unwrap_or(1);
    let moving = lowest(found, |place| place.moves);
    let open = moving.or_else(|| lowest(found, |place| !place.closed));
    Ok(open.unwrap_or_else(last))
}

fn lowest(found: &[Place], accepts: impl Fn(&Place) -> bool) -> Option<usize> {
    let accepted = found.iter().filter(|place| accepts(place));
    accepted.map(|place| place.wave).min()
}

/// Com histórias, a próxima onda é a de quem pode andar, mesmo que o número dela seja menor.
fn next_wave(turn: &Turn, found: &[Place], shown: usize) -> Option<usize> {
    if turn.has_stories() {
        return lowest(found, |place| place.moves && place.wave != shown);
    }
    lowest(found, |place| place.wave > shown)
}

fn row_of(tasks: &Tasks, turn: &Turn, file: &Path) -> Row {
    let doc = TaskDoc::at(file);
    let profile = models::task_profile(&tasks.harness, file);
    let model = models::for_profile(&tasks.harness, &profile)
        .map(|info| info.model)
        .unwrap_or_else(|_| NO_MODEL.to_string());
    Row {
        id: task_id_of(file),
        title: doc.get("title").unwrap_or_default(),
        status: status_of(file),
        profile,
        model,
        paths: doc
            .text()
            .map(|text| change_paths(&text))
            .unwrap_or_default(),
        out: classify(tasks, turn, file),
    }
}

/// A aprovada que divide arquivo com outra em andamento sai das prontas.
fn hold_rows(harness: &Harness, spec: &str, rows: &mut [Row]) -> Result<()> {
    for row in rows.iter_mut().filter(|row| row.out.is_none()) {
        if let Some(hold) = file_hold(harness, spec, &row.id)? {
            row.out = out(OutKind::Waiting, hold.reason());
        }
    }
    Ok(())
}

pub(super) fn build(tasks: &Tasks, spec: &str, wave: Option<u32>) -> Result<WavePlan> {
    if !is_spec_id(spec) {
        bail!("ID de spec inválido: '{spec}'");
    }
    let dir = tasks.tasks_root.join(spec);
    let files = task_files(tasks, spec)?;
    let computed = computed_waves(&dir, &files)?;
    let turn = Turn::load(&tasks.harness, spec)?;
    let place_of = |file: &PathBuf| {
        let closed = tasks.status.closed(&status_of(file));
        Some(Place {
            wave: wave_of(file, &computed)?,
            closed,
            moves: !closed && turn.takes(&task_id_of(file)),
        })
    };
    let found: Vec<Place> = files.iter().filter_map(place_of).collect();
    let number = chosen_wave(spec, wave, &found)?;
    let mut rows: Vec<Row> = files
        .iter()
        .filter(|file| wave_of(file, &computed) == Some(number))
        .map(|file| row_of(tasks, &turn, file))
        .collect();
    hold_rows(&tasks.harness, spec, &mut rows)?;
    let ready: Vec<(String, Vec<String>)> = rows
        .iter()
        .filter(|row| row.out.is_none())
        .map(|row| (row.id.clone(), row.paths.clone()))
        .collect();
    let groups = shared_groups(&ready);
    let solo: Vec<String> = ready
        .iter()
        .map(|(id, _)| id.clone())
        .filter(|id| !groups.iter().any(|group| group.tasks.contains(id)))
        .collect();
    let subagents = if solo.len() >= MIN_SUBAGENTS {
        solo
    } else {
        Vec::new()
    };
    Ok(WavePlan {
        spec: spec.to_string(),
        wave: number,
        next_wave: next_wave(&turn, &found, number),
        rows,
        groups,
        subagents,
        max_subagents: tasks.max_subagents(),
        accept: turn.acceptance(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn wave_of_task_prefers_the_recorded_wave() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join("vostok");
        crate::embedded::extract_to(&root).unwrap();
        let tasks = Tasks::new(Harness { root }).unwrap();
        for (id, wave, depends_on) in [
            ("TASK-01", "", ""),
            ("TASK-02", "", "TASK-01"),
            ("TASK-03", "wave: 3\n", "TASK-01"),
        ] {
            let folder = tasks.tasks_root.join("SPEC-001").join(id);
            fs::create_dir_all(&folder).unwrap();
            let state = format!("id: {id}\nstatus: executed\n{wave}depends_on: [{depends_on}]\n");
            fs::write(folder.join("estado.yml"), state).unwrap();
        }
        assert_eq!(wave_of_task(&tasks, "SPEC-001", "TASK-03").unwrap(), 3);
        assert_eq!(wave_of_task(&tasks, "SPEC-001", "TASK-02").unwrap(), 2);
        let error = wave_of_task(&tasks, "SPEC-001", "TASK-09").unwrap_err();
        assert!(error.to_string().contains("TASK-09 não existe"), "{error}");
    }
}
