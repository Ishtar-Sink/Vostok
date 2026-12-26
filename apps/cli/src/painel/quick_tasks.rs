//! A tarefa avulsa na API do painel: a lista "avulsas" e as rotas pelo ID dela (SPEC-108, RF-18).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::read::{estado_pairs, pair_value, task_row, Layout};
use super::{json_string, Painel, Reply};
use crate::commands::quick::task_ref::is_quick_id;
use crate::harness::Harness;

const STATE_FILE: &str = "estado.yml";

pub(super) fn owns(id: &str) -> bool {
    is_quick_id(id)
}

pub(super) fn spec_json(spec: &str) -> String {
    if owns(spec) {
        "null".to_string()
    } else {
        json_string(spec)
    }
}

/// Pasta de onde saem as ondas. A da própria avulsa não tem tarefas dentro, logo não dá onda.
pub(super) fn waves_dir<'a>(dir: &'a Path, spec: &str) -> &'a Path {
    if owns(spec) {
        dir
    } else {
        dir.parent().unwrap_or(dir)
    }
}

fn quick_ids(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| owns(name))
        .collect()
}

/// Pasta de cada avulsa e se está arquivada; a ativa prevalece sobre a arquivada de mesmo ID.
fn quick_folders(layout: &Layout) -> BTreeMap<String, (PathBuf, bool)> {
    let archived = quick_ids(&layout.archive).into_iter().map(|id| {
        let dir = layout.archive.join(&id).join("tasks").join(&id);
        (id, (dir, true))
    });
    let open = quick_ids(&layout.tasks).into_iter().map(|id| {
        let dir = layout.tasks.join(&id);
        (id, (dir, false))
    });
    archived
        .chain(open)
        .filter(|(_, (dir, _))| dir.join(STATE_FILE).is_file())
        .collect()
}

fn item(harness: &Harness, id: &str, dir: &Path, archived: bool) -> String {
    let state = estado_pairs(&dir.join(STATE_FILE));
    let promoted_to = match pair_value(&state, "promoted_to").as_str() {
        "" | "null" | "-" => "null".to_string(),
        spec => json_string(spec),
    };
    format!(
        "{{\"id\":{},\"title\":{},\"status\":{},\"promoted_to\":{promoted_to},\"archived\":{archived},\"progress\":{}}}",
        json_string(id),
        json_string(&pair_value(&state, "title")),
        json_string(&pair_value(&state, "status")),
        task_row(dir, harness, &BTreeMap::new())
    )
}

/// A visão de hoje com o campo `avulsas` no fim.
pub(super) fn overview(layout: &Layout) -> String {
    let harness = layout.harness();
    let items: Vec<String> = quick_folders(layout)
        .iter()
        .map(|(id, (dir, archived))| item(&harness, id, dir, *archived))
        .collect();
    let overview = layout.overview();
    let open = overview.strip_suffix('}').unwrap_or(&overview);
    format!("{open},\"avulsas\":[{}]}}", items.join(","))
}

pub(super) fn route(layout: &Layout, painel: &Painel, parts: &[&str]) -> Option<Reply> {
    let reply = match parts {
        ["api", "tarefas", id] if owns(id) => layout.task(id, id),
        ["api", "tarefas", id, "mudancas"] if owns(id) => layout.task_changes(id, id),
        _ => return super::questions::route(painel, parts),
    };
    Some(reply.unwrap_or_else(|error| error))
}
