//! Atribuição das chamadas ao escopo: a tarefa do último comando `vostok` com ID de tarefa (RF-05).

use std::path::{Path, PathBuf};

use crate::commands::project::is_project_id;
use crate::harness::Harness;
use crate::support::config_get;

/// Nome do arquivo das chamadas sem escopo (RN-03).
const UNSCOPED_FILE: &str = "sem-escopo.yml";
const UNSCOPED_LOCK: &str = "sem-escopo";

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

/// Escopo vigente de uma transcrição, guardado no cursor entre as coletas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeState {
    pub spec: Option<String>,
    pub task: Option<String>,
}

impl ScopeState {
    pub fn target(&self) -> Target {
        match (&self.spec, &self.task) {
            (Some(spec), Some(task)) => Target::Task {
                spec: spec.clone(),
                task: task.clone(),
            },
            _ => Target::Unscoped,
        }
    }

    pub fn to_pairs(&self) -> Vec<(String, String)> {
        [("spec", &self.spec), ("task", &self.task)]
            .into_iter()
            .filter_map(|(key, value)| value.clone().map(|value| (key.to_string(), value)))
            .collect()
    }

    pub fn from_pairs(pairs: &[(String, String)]) -> ScopeState {
        let find = |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        };
        ScopeState {
            spec: find("spec"),
            task: find("task"),
        }
    }
}

/// Prefixos dos IDs e a pasta das tarefas, para reconhecer e conferir os IDs dos comandos.
pub struct Ids {
    pub spec_prefix: String,
    pub task_prefix: String,
    pub tasks_dir: PathBuf,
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
        }
    }

    fn task_exists(&self, spec: &str, task: &str) -> bool {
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
    Spec(String),
    Project,
}

fn has_id(token: &str, prefix: &str) -> bool {
    token
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// IDs citados depois do primeiro `vostok` do comando, na ordem em que aparecem.
pub fn references(command: &str, ids: &Ids) -> Vec<Reference> {
    let words = tokens(command);
    let Some(start) = words.iter().position(|word| *word == "vostok") else {
        return Vec::new();
    };
    let words = &words[start + 1..];
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        if has_id(word, &ids.spec_prefix) {
            let next = words
                .get(at + 1)
                .filter(|next| has_id(next, &ids.task_prefix));
            found.push(match next {
                Some(task) => Reference::Task {
                    spec: word.to_string(),
                    task: task.to_string(),
                },
                None => Reference::Spec(word.to_string()),
            });
        } else if is_project_id(word) {
            found.push(Reference::Project);
        }
    }
    found
}

/// Aplica ao escopo a última referência do comando; devolve `true` só quando o escopo mudou.
pub fn observe(state: &mut ScopeState, command: &str, ids: &Ids) -> bool {
    let found = references(command, ids);
    let next = match found.last() {
        Some(Reference::Task { spec, task }) if ids.task_exists(spec, task) => ScopeState {
            spec: Some(spec.clone()),
            task: Some(task.clone()),
        },
        Some(Reference::Project) if !found.iter().any(is_spec_reference) => ScopeState::default(),
        _ => return false,
    };
    let changed = *state != next;
    *state = next;
    changed
}

fn is_spec_reference(reference: &Reference) -> bool {
    matches!(reference, Reference::Task { .. } | Reference::Spec(_))
}
