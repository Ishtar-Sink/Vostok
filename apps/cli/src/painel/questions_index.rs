//! Índice das perguntas em aberto por escopo no painel: `GET /api/perguntas` (SPEC-105, RF-29).

use serde_json::{json, Value};

use super::questions::harness_of;
use super::{json as json_reply, text, Painel, Reply};
use crate::commands::project::{self, is_project_id, ProjectState};
use crate::commands::question::state;
use crate::commands::question::store::{self, QuestionFile};
use crate::harness::Harness;
use crate::support::frontmatter_get;

pub(super) fn reading(painel: &Painel) -> Reply {
    let harness = harness_of(painel);
    let scopes = match store::scopes(&harness) {
        Ok(scopes) => scopes,
        Err(error) => return text(500, &format!("{error:#}")),
    };
    let entries: Vec<Value> = scopes
        .iter()
        .filter_map(|scope| entry(&harness, scope))
        .collect();
    json_reply(json!({ "escopos": entries }).to_string())
}

/// A linha do escopo, ou `None` quando ele não existe, está arquivado ou não tem pergunta em aberto.
fn entry(harness: &Harness, scope: &str) -> Option<Value> {
    let title = open_title(harness, scope)?;
    // Arquivo ilegível só tira o próprio escopo do índice; o erro aparece ao abrir o formulário.
    let file = QuestionFile::load(harness, scope).ok()?;
    let open = state::open_count(&state::statuses(&file.questions));
    (open > 0).then(|| json!({ "escopo": scope, "titulo": title, "abertas": open }))
}

fn open_title(harness: &Harness, scope: &str) -> Option<String> {
    if is_project_id(scope) {
        return ProjectState::load(harness, scope)
            .ok()
            .map(|state| state.title);
    }
    let files = project::spec_files(harness, scope).ok()?;
    let file = files.first()?;
    if harness
        .path("archive")
        .is_ok_and(|archive| file.starts_with(archive))
    {
        return None;
    }
    let title = frontmatter_get(file, "title").ok()?;
    Some(title.trim_matches('"').to_string())
}
