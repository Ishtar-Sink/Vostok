//! O estado de cada história e a da vez, calculados pelas tarefas e pela última decisão (SPEC-115,
//! RF-13 e RN-08). Nada disso é gravado.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::project;
use crate::commands::quick::task_ref::is_spec_id;
use crate::commands::task::{
    id_list, status_of, task_entries, task_id_of, Statuses, TaskDoc, Tasks,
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
}

impl Member {
    fn read(id: &str, folder: &Path, names: &Statuses) -> Self {
        let status = status_of(folder);
        let field = |key: &str| TaskDoc::at(folder).get(key).unwrap_or_default();
        let cancelled = status == names.cancelled;
        let waiting = [&names.pending, &names.approved, &names.queued];
        Self {
            id: id.to_string(),
            title: field("title"),
            folder: folder.to_path_buf(),
            covers: id_list(folder, "covers"),
            cancel_reason: field("cancel_reason"),
            cancelled,
            closed: cancelled || status == names.done,
            started: !cancelled && !waiting.contains(&&status),
            status,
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

    /// Se há tarefa aberta e nenhum aceite a esperar.
    fn can_run(&self) -> bool {
        self.waits_on.is_empty() && self.closed_count() < self.members.len()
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
        let dir = tasks_dir(tasks, spec_id)?;
        let stories = standings(store::load(&dir)?, &dir, &tasks.status)?;
        Ok(Self {
            spec_id: spec_id.to_string(),
            current: current(&stories),
            stories,
        })
    }

    pub(crate) fn find(&self, id: &str) -> Option<&Standing> {
        self.stories.iter().find(|story| story.record.id == id)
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
    let folders: HashMap<String, PathBuf> = task_entries(dir)?
        .into_iter()
        .map(|folder| (task_id_of(&folder), folder))
        .collect();
    let mut stories: Vec<Standing> = records
        .into_iter()
        .map(|record| {
            let found = record
                .tasks
                .iter()
                .filter_map(|id| folders.get_key_value(id));
            let members: Vec<Member> = found
                .map(|(id, folder)| Member::read(id, folder, names))
                .collect();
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
