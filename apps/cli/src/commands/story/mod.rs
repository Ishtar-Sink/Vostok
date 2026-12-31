//! Histórias de uma spec: o nível entre a spec e as tarefas e os limites que decidem quando o plano as
//! traz (SPEC-115).

mod content;
pub(crate) mod extension;
pub mod level;
pub(crate) mod plan_map;
pub(crate) mod proofs;
pub mod propose;
mod show;
pub(crate) mod state;
pub(crate) mod store;
pub(crate) mod validate;
pub(crate) mod waves;

use anyhow::{bail, Result};
use clap::Subcommand;

use self::proofs::Sheet;
use self::state::Board;
use super::guide::report::Report;
use super::task::Tasks;
use crate::harness::Harness;
use crate::support::config_get;

const TASKS_FILE: &str = "tasks.yml";
const THRESHOLD_KEY: &str = "story_threshold";
const MAX_TASKS_KEY: &str = "story_max_tasks";
const DEFAULT_LIMIT: u32 = 3;
const MIN_THRESHOLD: u32 = 0;
const MIN_MAX_TASKS: u32 = 1;

#[derive(Debug, Subcommand)]
pub enum StoryCommand {
    /// Histórias da spec, com estado e a da vez.
    List {
        spec_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Critérios, tarefas e provas de uma história.
    Show {
        spec_id: String,
        sto_id: String,
        #[arg(long)]
        json: bool,
    },
}

pub fn run(command: StoryCommand) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    match command {
        StoryCommand::List { spec_id, json } => {
            show::list(&Board::load(&tasks, &spec_id)?).finish(json)
        }
        StoryCommand::Show {
            spec_id,
            sto_id,
            json,
        } => show_one(&tasks, &spec_id, &sto_id)?.finish(json),
    }
}

fn show_one(tasks: &Tasks, spec_id: &str, sto_id: &str) -> Result<Report> {
    let board = Board::load(tasks, spec_id)?;
    if board.stories.is_empty() {
        bail!("a spec {spec_id} não tem histórias; não há o que mostrar");
    }
    let Some(standing) = board.find(sto_id) else {
        bail!("história {sto_id} não encontrada em {spec_id}; veja: vostok story list {spec_id}");
    };
    let sheet = Sheet::of(tasks, standing)?;
    Ok(show::show(&board, standing, &sheet))
}

/// Limites de `config/tasks.yml`: até `threshold` tarefas o plano dispensa histórias (0 desliga), e
/// `max_tasks` é o tamanho sugerido de cada uma. `warnings` traz os valores inválidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryLimits {
    pub threshold: u32,
    pub max_tasks: u32,
    pub warnings: Vec<String>,
}

pub fn limits(harness: &Harness) -> StoryLimits {
    let mut warnings = Vec::new();
    let mut read = |key: &str, minimum: u32| {
        limit(harness, key, minimum).unwrap_or_else(|warning| {
            warnings.push(warning);
            DEFAULT_LIMIT
        })
    };
    let threshold = read(THRESHOLD_KEY, MIN_THRESHOLD);
    let max_tasks = read(MAX_TASKS_KEY, MIN_MAX_TASKS);
    StoryLimits {
        threshold,
        max_tasks,
        warnings,
    }
}

/// O valor da chave, ou o padrão quando ela falta; `Err` traz o aviso do valor inválido.
fn limit(harness: &Harness, key: &str, minimum: u32) -> Result<u32, String> {
    let Ok(text) = config_get(&harness.config_file(TASKS_FILE), key) else {
        return Ok(DEFAULT_LIMIT);
    };
    let value = text.parse().ok().filter(|value| *value >= minimum);
    value.ok_or_else(|| {
        format!("{key} em config/tasks.yml vale '{text}', que não é um número inteiro a partir de {minimum}; usando {DEFAULT_LIMIT}")
    })
}
