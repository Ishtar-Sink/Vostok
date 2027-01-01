//! O estado de cada história e a da vez, calculados pelas tarefas e pela última decisão (SPEC-115,
//! RF-13 e RN-08). Nada disso é gravado.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::project;
use crate::commands::quick::task_ref::is_spec_id;
use crate::commands::task::{
    id_list, status_of, task_entries, task_id_of, waiting_of, Statuses, TaskDoc, Tasks,
};

use super::content::DecisionResult;
use super::store::{self, Record};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Cancelled,
    Accepted,
    Ready,
    Rejected,
    InProgress,
    Held,
    Planned,
}

impl State {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Accepted => "accepted",
            Self::Ready => "ready",
            Self::Rejected => "rejected",
            Self::InProgress => "in_progress",
            Self::Held => "held",
            Self::Planned => "planned",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelada",
            Self::Accepted => "aceita",
            Self::Ready => "pronta para o aceite",
            Self::Rejected => "em correção",
            Self::InProgress => "em execução",
            Self::Held => "à espera de aceite",
            Self::Planned => "a fazer",
        }
    }

    /// Estado em que a história já não segura as que dependem dela.
    fn releases(self) -> bool {
        matches!(self, Self::Cancelled | Self::Accepted)
    }
}

/// Uma tarefa da história.
pub(crate) struct Member {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) status: String,
    pub(crate) folder: PathBuf,
    pub(crate) covers: Vec<String>,
    pub(crate) cancel_reason: String,
    pub(crate) cancelled: bool,
    /// Concluída ou cancelada.
    pub(crate) closed: bool,
    pub(crate) started: bool,
    /// Ainda não começou nem está na fila.
    pub(crate) parked: bool,
    /// Terminou e só espera outra tarefa para fechar.
    pub(crate) waits_closing: bool,
    /// À espera, direto ou em cadeia, de tarefa aberta de fora da história.
    pub(crate) held_outside: bool,
    /// Tarefas sem as quais esta não anda: as dependências ou, na que terminou, as do fechamento.
    awaits: Vec<String>,
}

impl Member {
    fn read(id: &str, folder: &Path, names: &Statuses, found: &Found) -> Self {
        let status = status_of(folder);
        let finished = status == names.executed || status == names.validating;
        let closers = id_list(folder, "closes_after");
        let field = |key: &str| TaskDoc::at(folder).get(key).unwrap_or_default();
        let cancelled = status == names.cancelled;
        let waiting = [&names.pending, &names.approved, &names.queued];
        let parked = status == names.pending || status == names.approved;
        let waits_closing =
            finished && closers.iter().any(|closer| !found.is_closed(closer, names));
        let awaits = if parked {
            id_list(folder, "depends_on")
        } else if status == names.blocked {
            waiting_of(folder)
        } else if waits_closing {
            closers
        } else {
            Vec::new()
        };
        Self {
            id: id.to_string(),
            title: field("title"),
            folder: folder.to_path_buf(),
            covers: id_list(folder, "covers"),
            cancel_reason: field("cancel_reason"),
            cancelled,
            closed: cancelled || status == names.done,
            started: !cancelled && !waiting.contains(&&status),
            parked,
            waits_closing,
            held_outside: false,
            awaits,
            status,
        }
    }
}

/// As tarefas da pasta, com o status e o caminho de cada uma.
struct Found(HashMap<String, (String, PathBuf)>);

impl Found {
    fn read(dir: &Path) -> Result<Self> {
        let entries = task_entries(dir)?.into_iter();
        let found = entries.map(|folder| (task_id_of(&folder), (status_of(&folder), folder)));
        Ok(Self(found.collect()))
    }

    fn is_closed(&self, id: &str, names: &Statuses) -> bool {
        self.0.get(id).is_some_and(|task| names.closed(&task.0))
    }

    /// As tarefas da história que ainda têm arquivo.
    fn members(&self, ids: &[String], names: &Statuses) -> Vec<Member> {
        let read = |id: &String| {
            let (_, folder) = self.0.get(id)?;
            Some(Member::read(id, folder, names, self))
        };
        let mut members: Vec<Member> = ids.iter().filter_map(read).collect();
        self.mark_held(&mut members, names);
        members
    }

    /// Repete até nada mudar: a tarefa que depende de uma marcada também é marcada.
    fn mark_held(&self, members: &mut [Member], names: &Statuses) {
        let own: HashSet<String> = members.iter().map(|member| member.id.clone()).collect();
        let mut held: HashSet<String> = HashSet::new();
        loop {
            let holds = |id: &String| {
                let open = self.0.contains_key(id) && !self.is_closed(id, names);
                open && (!own.contains(id) || held.contains(id))
            };
            let marked: HashSet<String> = members
                .iter()
                .filter(|member| member.awaits.iter().any(holds))
                .map(|member| member.id.clone())
                .collect();
            if marked == held {
                break;
            }
            held = marked;
        }
        for member in members {
            member.held_outside = held.contains(&member.id);
        }
    }
}

/// Uma história com o estado calculado.
pub(crate) struct Standing {
    pub(crate) record: Record,
    pub(crate) state: State,
    pub(crate) members: Vec<Member>,
    /// Dependências que ainda não foram aceitas nem canceladas.
    pub(crate) waits_on: Vec<String>,
}

impl Standing {
    pub(crate) fn closed_count(&self) -> usize {
        self.members.iter().filter(|member| member.closed).count()
    }

    fn has_started(&self) -> bool {
        self.members.iter().any(|member| member.started)
    }

    /// Se nenhum aceite a segura e há tarefa aberta que ela mesma pode levar adiante.
    fn can_run(&self) -> bool {
        let moves =
            |member: &Member| !member.closed && !member.waits_closing && !member.held_outside;
        self.waits_on.is_empty() && self.members.iter().any(moves)
    }
}

/// As histórias de uma spec, na ordem do mapa.
pub(crate) struct Board {
    pub(crate) spec_id: String,
    pub(crate) stories: Vec<Standing>,
    /// ID da história da vez.
    pub(crate) current: Option<String>,
}

impl Board {
    pub(crate) fn load(tasks: &Tasks, spec_id: &str) -> Result<Self> {
        if !is_spec_id(spec_id) || project::spec_files(&tasks.harness, spec_id)?.is_empty() {
            bail!("spec {spec_id} não encontrada");
        }
        Self::of_dir(tasks, spec_id, &tasks_dir(tasks, spec_id)?)
    }

    /// O quadro da spec em andamento; `None` na tarefa avulsa e na spec sem tarefas ou sem histórias.
    pub(crate) fn read(tasks: &Tasks, spec_id: &str) -> Result<Option<Self>> {
        let dir = tasks.tasks_root.join(spec_id);
        if !is_spec_id(spec_id) || !dir.is_dir() {
            return Ok(None);
        }
        let board = Self::of_dir(tasks, spec_id, &dir)?;
        Ok((!board.stories.is_empty()).then_some(board))
    }

    /// O quadro das tarefas de `dir`, a pasta ativa ou a do arquivo.
    pub(crate) fn of_dir(tasks: &Tasks, spec_id: &str, dir: &Path) -> Result<Self> {
        let stories = standings(store::load(dir)?, dir, &tasks.status)?;
        Ok(Self {
            spec_id: spec_id.to_string(),
            current: current(&stories),
            stories,
        })
    }

    pub(crate) fn find(&self, id: &str) -> Option<&Standing> {
        self.stories.iter().find(|story| story.record.id == id)
    }

    /// As histórias que dependem direto desta e já têm tarefa começada.
    pub(crate) fn started_dependents(&self, id: &str) -> Vec<&Standing> {
        let depends = |story: &&Standing| story.record.depends.iter().any(|on| on == id);
        let dependents = self.stories.iter().filter(depends);
        dependents.filter(|story| story.has_started()).collect()
    }
}

/// A pasta ativa das tarefas ou, na spec arquivada, a do arquivo.
fn tasks_dir(tasks: &Tasks, spec_id: &str) -> Result<PathBuf> {
    let active = tasks.tasks_root.join(spec_id);
    if active.is_dir() {
        return Ok(active);
    }
    Ok(tasks.harness.path("archive")?.join(spec_id).join("tasks"))
}

fn standings(records: Vec<Record>, dir: &Path, names: &Statuses) -> Result<Vec<Standing>> {
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let found = Found::read(dir)?;
    let mut stories: Vec<Standing> = records
        .into_iter()
        .map(|record| {
            let members = found.members(&record.tasks, names);
            Standing {
                state: state_of(&members, record.last_result(), false),
                members,
                waits_on: Vec::new(),
                record,
            }
        })
        .collect();
    let released: BTreeSet<String> = stories
        .iter()
        .filter(|story| story.state.releases())
        .map(|story| story.record.id.clone())
        .collect();
    for story in &mut stories {
        let depends = story.record.depends.iter();
        story.waits_on = depends
            .filter(|id| !released.contains(*id))
            .cloned()
            .collect();
        let waits = !story.waits_on.is_empty();
        story.state = state_of(&story.members, story.record.last_result(), waits);
    }
    Ok(stories)
}

/// A primeira linha da tabela "Estados da história" que se aplica.
fn state_of(members: &[Member], last: Option<DecisionResult>, waits: bool) -> State {
    let has_tasks = !members.is_empty();
    let all_closed = members.iter().all(|member| member.closed);
    if has_tasks && members.iter().all(|member| member.cancelled) {
        State::Cancelled
    } else if has_tasks && all_closed && last == Some(DecisionResult::Accepted) {
        State::Accepted
    } else if has_tasks && all_closed {
        State::Ready
    } else if !all_closed && last == Some(DecisionResult::Rejected) {
        State::Rejected
    } else if members.iter().any(|member| member.started) {
        State::InProgress
    } else if waits {
        State::Held
    } else {
        State::Planned
    }
}

/// Entre as que podem andar, a primeira que já começou; sem nenhuma começada, a primeira do mapa.
fn current(stories: &[Standing]) -> Option<String> {
    let mut open = stories.iter().filter(|story| story.can_run()).peekable();
    let first = open.peek().copied();
    let chosen = open.find(|story| story.has_started()).or(first)?;
    Some(chosen.record.id.clone())
}
