//! Estado do projeto (`estado.yml`): leitura e gravação. Os campos de pausa só são gravados enquanto o projeto está pausado (SPEC-127).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::project::{existing_project, project_dir, scalar, STATE_FILE};
use crate::harness::Harness;
use crate::support::yaml_escape;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rounds {
    pub decompose: u32,
    pub refine: u32,
    pub analyze: u32,
    pub refine_open: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectState {
    pub id: String,
    pub title: String,
    pub status: String,
    pub created_at: String,
    pub decomposition_hash: Option<String>,
    pub approved_hash: Option<String>,
    pub research: String,
    pub research_reason: Option<String>,
    pub rounds: Rounds,
    pub autonomy: Option<Vec<(String, String)>>,
    pub paused_at: Option<String>,
    pub paused_reason: Option<String>,
}

impl ProjectState {
    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn load(harness: &Harness, project_id: &str) -> Result<ProjectState> {
        read_state(&existing_project(harness, project_id)?.join(STATE_FILE))
    }

    /// Regrava o `estado.yml` inteiro, nas chaves e na ordem do template.
    pub fn save(&self, harness: &Harness) -> Result<()> {
        let file = project_dir(harness, &self.id).join(STATE_FILE);
        fs::write(&file, self.render())
            .with_context(|| format!("não foi possível gravar {}", file.display()))
    }

    fn render(&self) -> String {
        let optional = |value: &Option<String>| value.clone().unwrap_or_else(|| "null".into());
        let mut out = format!(
            "id: {}\ntitle: \"{}\"\nstatus: {}\ncreated_at: {}\ndecomposition_hash: {}\n\
             approved_hash: {}\nresearch: {}\nresearch_reason: {}\nrounds:\n  decompose: {}\n  \
             refine: {}\n  analyze: {}\n  refine_open: {}\n",
            self.id,
            yaml_escape(&self.title),
            self.status,
            self.created_at,
            optional(&self.decomposition_hash),
            optional(&self.approved_hash),
            self.research,
            optional(&self.research_reason),
            self.rounds.decompose,
            self.rounds.refine,
            self.rounds.analyze,
            optional(&self.rounds.refine_open.map(|round| round.to_string())),
        );
        match &self.autonomy {
            None => out.push_str("autonomy: null\n"),
            Some(entries) => {
                out.push_str("autonomy:\n");
                for (key, value) in entries {
                    out.push_str(&format!("  {key}: {value}\n"));
                }
            }
        }
        if let Some(paused_at) = &self.paused_at {
            out.push_str(&format!(
                "paused_at: {paused_at}\npaused_reason: \"{}\"\n",
                yaml_escape(self.paused_reason.as_deref().unwrap_or(""))
            ));
        }
        out
    }
}

pub(crate) fn read_state(file: &Path) -> Result<ProjectState> {
    let content = fs::read_to_string(file)
        .with_context(|| format!("não foi possível ler {}", file.display()))?;
    Ok(parse_state(&content))
}

fn nullable(value: &str) -> Option<String> {
    let value = scalar(value);
    (!value.is_empty() && value != "null").then_some(value)
}

fn parse_state(content: &str) -> ProjectState {
    let mut top: HashMap<String, String> = HashMap::new();
    let mut rounds: HashMap<String, String> = HashMap::new();
    let mut autonomy: Vec<(String, String)> = Vec::new();
    let mut block = String::new();
    for line in content.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if line.starts_with(' ') {
            let entry = (key.trim().to_string(), value.trim().to_string());
            match block.as_str() {
                "rounds" => {
                    rounds.insert(entry.0, entry.1);
                }
                "autonomy" => autonomy.push(entry),
                _ => {}
            }
        } else {
            block = key.trim().to_string();
            top.insert(block.clone(), value.trim().to_string());
        }
    }
    let text = |key: &str| top.get(key).map(|value| scalar(value)).unwrap_or_default();
    let optional = |key: &str| top.get(key).and_then(|value| nullable(value));
    let round = |key: &str| {
        rounds
            .get(key)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    };
    let autonomy_inline = top.get("autonomy").is_some_and(|value| !value.is_empty());
    let paused_at = optional("paused_at");
    ProjectState {
        id: text("id"),
        title: text("title"),
        status: text("status"),
        created_at: text("created_at"),
        decomposition_hash: optional("decomposition_hash"),
        approved_hash: optional("approved_hash"),
        research: text("research"),
        research_reason: optional("research_reason"),
        rounds: Rounds {
            decompose: round("decompose"),
            refine: round("refine"),
            analyze: round("analyze"),
            refine_open: rounds
                .get("refine_open")
                .and_then(|value| nullable(value))
                .and_then(|value| value.parse().ok()),
        },
        autonomy: (!autonomy_inline && !autonomy.is_empty()).then_some(autonomy),
        paused_at,
        paused_reason: top.get("paused_reason").map(|value| scalar(value)),
    }
}

#[cfg(test)]
#[path = "project_state_tests.rs"]
mod tests;
