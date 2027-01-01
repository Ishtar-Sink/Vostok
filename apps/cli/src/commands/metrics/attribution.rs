//! Atribuição das chamadas ao escopo: a tarefa, a onda, a etapa da spec e o subagente (RF-05 a RF-09).

use std::fs;
use std::path::{Path, PathBuf};

use super::store::{MetricsFile, Pending};
use super::transcript::Event;
use crate::commands::project::is_project_id;
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

/// Nome do arquivo das chamadas sem escopo (RN-03).
const UNSCOPED_FILE: &str = "sem-escopo.yml";
const UNSCOPED_LOCK: &str = "sem-escopo";
const IN_PROGRESS: &str = "in_progress";
const README: &str = "README.md";
const STATUS_LINE: &str = "- **Status:**";

/// Onde uma chamada é somada.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Unscoped,
    Task { spec: String, task: String },
    Spec { spec: String, stage: String },
}

impl Target {
    pub fn file(&self, metrics_dir: &Path) -> PathBuf {
        match self {
            Target::Unscoped => metrics_dir.join(UNSCOPED_FILE),
            Target::Task { spec, task } => metrics_dir.join(spec).join(format!("{task}.yml")),
            Target::Spec { spec, .. } => metrics_dir.join(spec).join("spec.yml"),
        }
    }

    pub fn lock_name(&self) -> String {
        match self {
            Target::Unscoped => UNSCOPED_LOCK.to_string(),
            Target::Task { spec, task } => format!("{spec}-{task}"),
            Target::Spec { spec, .. } => format!("{spec}-spec"),
        }
    }
}

/// Etapa da spec quando nenhuma skill conhecida foi carregada (RF-09).
pub const DEFAULT_STAGE: &str = "preparo";
/// Separador das tarefas na chave do acúmulo da onda.
const WAVE_SEPARATOR: char = '+';

/// Etapa da spec de cada skill (RF-09); outra skill não muda a etapa.
pub fn stage_of(skill: &str) -> Option<&'static str> {
    match skill {
        "refine-spec" | "adjust-spec" | "approve-spec" | "plan-tasks" | "adjust-plan"
        | "approve-plan" => Some("preparo"),
        "execute-task" | "finish-task" | "adjust-task" | "approve-task" | "review-evidence"
        | "conduct" | "conduct-spec" | "accept-story" => Some("execucao"),
        "finalize-spec" => Some("fechamento"),
        _ => None,
    }
}

/// Escopo vigente de uma transcrição, guardado no cursor entre as coletas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeState {
    pub spec: Option<String>,
    pub task: Option<String>,
    pub wave: Vec<String>,
    pub stage: Option<String>,
    /// Subagente com `task brief`: a transcrição inteira fica na tarefa do brief (RF-08).
    pub pinned: bool,
    /// Subagente sem ID próprio, no escopo herdado da sessão principal (CB-06).
    pub inherited: bool,
}

impl ScopeState {
    pub fn is_wave(&self) -> bool {
        self.wave.len() > 1
    }

    pub fn target(&self) -> Target {
        let Some(spec) = self.spec.clone() else {
            return Target::Unscoped;
        };
        if let Some(task) = &self.task {
            return Target::Task {
                spec,
                task: task.clone(),
            };
        }
        if self.is_wave() {
            let task = self.wave.join(&WAVE_SEPARATOR.to_string());
            return Target::Task { spec, task };
        }
        let stage = self.stage.as_deref().unwrap_or(DEFAULT_STAGE).to_string();
        Target::Spec { spec, stage }
    }

    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let wave = (!self.wave.is_empty()).then(|| self.wave.join(&WAVE_SEPARATOR.to_string()));
        let flag = |on: bool| on.then(|| "true".to_string());
        [
            ("spec", self.spec.clone()),
            ("task", self.task.clone()),
            ("wave", wave),
            ("stage", self.stage.clone()),
            ("pinned", flag(self.pinned)),
            ("inherited", flag(self.inherited)),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key.to_string(), value)))
        .collect()
    }

    pub fn from_pairs(pairs: &[(String, String)]) -> ScopeState {
        let find = |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        };
        let wave = find("wave")
            .map(|wave| wave.split(WAVE_SEPARATOR).map(str::to_string).collect())
            .unwrap_or_default();
        ScopeState {
            spec: find("spec"),
            task: find("task"),
            wave,
            stage: find("stage"),
            pinned: find("pinned").is_some_and(|value| value == "true"),
            inherited: find("inherited").is_some_and(|value| value == "true"),
        }
    }

    fn of_task(spec: &str, task: &str) -> ScopeState {
        ScopeState {
            spec: Some(spec.to_string()),
            task: Some(task.to_string()),
            ..ScopeState::default()
        }
    }
}

/// Prefixos dos IDs e a pasta das tarefas, para reconhecer e conferir os IDs dos comandos.
pub struct Ids {
    pub spec_prefix: String,
    pub task_prefix: String,
    pub tasks_dir: PathBuf,
    pub in_progress: String,
}

impl Ids {
    pub fn load(harness: &Harness) -> Ids {
        let prefix = |file: &str, default: &str| {
            config_get(&harness.config_file(file), "id.prefix")
                .unwrap_or_else(|_| default.to_string())
        };
        Ids {
            spec_prefix: prefix("specs.yml", "SPEC"),
            task_prefix: prefix("tasks.yml", "TASK"),
            tasks_dir: harness
                .path("tasks")
                .unwrap_or_else(|_| harness.root.join("work/tasks")),
            in_progress: config_get(&harness.config_file("tasks.yml"), "status.in_progress")
                .unwrap_or_else(|_| IN_PROGRESS.to_string()),
        }
    }

    /// Tarefas da spec em execução, em ordem de nome, pelo `README.md` da pasta ou pelo front-matter
    /// do arquivo único; nunca pelo `estado.yml` (RN-06).
    pub fn tasks_in_progress(&self, spec: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.tasks_dir.join(spec)) else {
            return Vec::new();
        };
        let mut tasks: Vec<String> = entries
            .flatten()
            .filter_map(|entry| self.in_progress_task(&entry.path()))
            .collect();
        tasks.sort();
        tasks.dedup();
        tasks
    }

    fn in_progress_task(&self, path: &Path) -> Option<String> {
        let name = path.file_name()?.to_str()?;
        if path.is_dir() {
            let readme = fs::read_to_string(path.join(README)).ok()?;
            let line = format!("{STATUS_LINE} {}", self.in_progress);
            return readme
                .lines()
                .any(|text| text.trim() == line)
                .then(|| name.to_string());
        }
        let task = name.strip_suffix(".md")?;
        let status = frontmatter_get(path, "status").ok()?;
        (status == self.in_progress).then(|| task.to_string())
    }

    pub(crate) fn task_exists(&self, spec: &str, task: &str) -> bool {
        let spec_dir = self.tasks_dir.join(spec);
        spec_dir.join(task).is_dir() || spec_dir.join(format!("{task}.md")).is_file()
    }
}

/// Palavras de um comando: tudo fora de letras, dígitos, `-` e `_` separa.
pub fn tokens(command: &str) -> Vec<&str> {
    command
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
        .filter(|token| !token.is_empty())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    Task { spec: String, task: String },
    Brief { spec: String, task: String },
    Spec(String),
    Skill(String),
    Project,
}

pub(crate) fn has_id(token: &str, prefix: &str) -> bool {
    token
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// IDs citados depois do primeiro `vostok` do comando, na ordem em que aparecem, e a skill do
/// `context load --skill`.
pub fn references(command: &str, ids: &Ids) -> Vec<Reference> {
    let words = tokens(command);
    let Some(start) = words.iter().position(|word| *word == "vostok") else {
        return Vec::new();
    };
    let words = &words[start + 1..];
    let brief = words.starts_with(&["task", "brief"]);
    let mut found = Vec::new();
    if let Some(skill) = skill_of(words) {
        found.push(Reference::Skill(skill.to_string()));
    }
    for (at, word) in words.iter().enumerate() {
        if has_id(word, &ids.spec_prefix) {
            let next = words
                .get(at + 1)
                .filter(|next| has_id(next, &ids.task_prefix));
            let (spec, task) = (word.to_string(), next.map(|task| task.to_string()));
            found.push(match task {
                Some(task) if brief => Reference::Brief { spec, task },
                Some(task) => Reference::Task { spec, task },
                None => Reference::Spec(spec),
            });
        } else if is_project_id(word) {
            found.push(Reference::Project);
        }
    }
    found
}

fn skill_of<'a>(words: &[&'a str]) -> Option<&'a str> {
    if !words.starts_with(&["context", "load"]) {
        return None;
    }
    let at = words.iter().position(|word| *word == "--skill")?;
    words.get(at + 1).copied()
}

/// Aplica ao escopo as referências do comando; devolve `true` só quando o escopo mudou.
pub fn observe(state: &mut ScopeState, command: &str, ids: &Ids) -> bool {
    if state.pinned {
        return false;
    }
    let before = state.target();
    let (skills, found): (Vec<Reference>, Vec<Reference>) = references(command, ids)
        .into_iter()
        .partition(|reference| matches!(reference, Reference::Skill(_)));
    let stage = skills.iter().rev().find_map(|skill| match skill {
        Reference::Skill(skill) => stage_of(skill),
        _ => None,
    });
    if let Some(stage) = stage {
        state.stage = Some(stage.to_string());
    }
    if let Some(next) = scope_after(&found, ids, state.stage.clone()) {
        *state = next;
    }
    state.target() != before
}

/// Escopo depois da última referência com ID; `None` quando ela não muda o escopo.
fn scope_after(found: &[Reference], ids: &Ids, stage: Option<String>) -> Option<ScopeState> {
    let next = match found.last()? {
        Reference::Task { spec, task } | Reference::Brief { spec, task }
            if ids.task_exists(spec, task) =>
        {
            ScopeState::of_task(spec, task)
        }
        Reference::Spec(spec) => spec_scope(spec, ids),
        Reference::Project if found.iter().all(|found| *found == Reference::Project) => {
            ScopeState::default()
        }
        _ => return None,
    };
    Some(ScopeState { stage, ..next })
}

/// Comando só com a spec: a única tarefa em execução, a onda com todas ou a spec (RF-06, RF-07).
fn spec_scope(spec: &str, ids: &Ids) -> ScopeState {
    let mut tasks = ids.tasks_in_progress(spec);
    if tasks.len() == 1 {
        return ScopeState::of_task(spec, &tasks.remove(0));
    }
    ScopeState {
        spec: Some(spec.to_string()),
        wave: tasks,
        ..ScopeState::default()
    }
}

/// O primeiro `task brief` de tarefa existente nos comandos de um subagente (RF-08).
pub fn brief_of(events: &[Event], ids: &Ids) -> Option<(String, String)> {
    events.iter().find_map(|event| {
        let Event::Command(command) = event else {
            return None;
        };
        references(command, ids)
            .into_iter()
            .find_map(|reference| match reference {
                Reference::Brief { spec, task } if ids.task_exists(&spec, &task) => {
                    Some((spec, task))
                }
                _ => None,
            })
    })
}

/// Escopo de um subagente com brief: a tarefa do brief, sem seguir outros comandos.
pub fn pinned(spec: &str, task: &str) -> ScopeState {
    ScopeState {
        pinned: true,
        ..ScopeState::of_task(spec, task)
    }
}

/// Reparte o acúmulo de cada onda entre as tarefas dela em partes iguais; o resto vai uma unidade
/// por vez a partir da primeira tarefa, para a soma das partes ser o total (RN-04).
pub fn spread_waves(waves: &Pending, pending: &mut Pending) {
    for (target, delta) in &waves.deltas {
        let Target::Task { spec, task } = target else {
            continue;
        };
        let tasks: Vec<&str> = task.split(WAVE_SEPARATOR).collect();
        for (at, task) in tasks.iter().enumerate() {
            let part = share(delta, at as u64, tasks.len() as u64);
            let target = Target::Task {
                spec: spec.clone(),
                task: task.to_string(),
            };
            add_into(pending.deltas.entry(target).or_default(), &part);
        }
    }
}

pub(crate) fn share(delta: &MetricsFile, at: u64, count: u64) -> MetricsFile {
    let part = |total: u64| total / count + u64::from(at < total % count);
    MetricsFile {
        calls: part(delta.calls),
        turns: part(delta.turns),
        input: part(delta.input),
        cache_read: part(delta.cache_read),
        cache_write: part(delta.cache_write),
        output: part(delta.output),
        active_seconds: part(delta.active_seconds),
        waits: part(delta.waits),
        wait_seconds: part(delta.wait_seconds),
        truncated_outputs: part(delta.truncated_outputs),
        max_context: delta.max_context,
        main_max_context: delta.main_max_context,
        ..MetricsFile::default()
    }
}

pub fn add_into(target: &mut MetricsFile, part: &MetricsFile) {
    target.calls += part.calls;
    target.turns += part.turns;
    target.input += part.input;
    target.cache_read += part.cache_read;
    target.cache_write += part.cache_write;
    target.output += part.output;
    target.active_seconds += part.active_seconds;
    target.waits += part.waits;
    target.wait_seconds += part.wait_seconds;
    target.truncated_outputs += part.truncated_outputs;
    target.max_context = target.max_context.max(part.max_context);
    target.main_max_context = target.main_max_context.max(part.main_max_context);
    for (stage, totals) in &part.stages {
        let entry = target.stages.entry(stage.clone()).or_default();
        entry.calls += totals.calls;
        entry.equivalent += totals.equivalent;
    }
}
