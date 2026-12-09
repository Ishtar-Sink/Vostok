//! Chaves do detalhamento das tarefas no catálogo do painel (SPEC-123).

use serde_json::{json, Value};

use crate::models::PROFILES;
use crate::settings_catalog::{boolean, list, number, CatalogEntry, TASKS};

const DETAIL_SINGLE_PASS: &str = "detail_single_pass";

pub const BY_DEPENDENCY: CatalogEntry = boolean(
    "tasks.detail_by_dependency",
    TASKS,
    "Detalhar por dependência",
    "Detalha só as tarefas cujas dependências já terminaram, em vez de todas de uma vez.",
);

pub const SINGLE_PASS: CatalogEntry = list(
    "tasks.detail_single_pass",
    TASKS,
    "Perfis detalhados em passada única",
    "Perfis cuja tarefa é detalhada por um só subagente em vez do trio. Opções: mecanica, padrao, julgamento (profile_levels).",
);

pub const MODEL_BY_PROFILE: CatalogEntry = boolean(
    "tasks.detail_model_by_profile",
    TASKS,
    "Modelo do detalhamento pelo perfil",
    "O detalhamento de cada tarefa usa o modelo do perfil dela, em vez do mais capaz.",
);

pub const TASKS_PER_SUBAGENT: CatalogEntry = number(
    "tasks.detail_tasks_per_subagent",
    TASKS,
    "Tarefas por subagente",
    "Máximo de tarefas de passada única que um subagente detalha.",
);

pub const BRIEF_WINDOW: CatalogEntry = number(
    "tasks.detail_brief_window",
    TASKS,
    "Linhas de cada trecho do briefing",
    "Linhas do intervalo de cada trecho de código do briefing do detalhamento.",
);

/// Só a lista de perfis em passada única é restrita aos perfis conhecidos; as demais listas passam.
pub fn check_profiles(key: &str, items: Vec<String>) -> Result<Value, String> {
    if key != SINGLE_PASS.key {
        return Ok(json!(items));
    }
    match items.iter().find(|item| !PROFILES.contains(&item.as_str())) {
        Some(item) => Err(format!(
            "{DETAIL_SINGLE_PASS} tem o perfil '{item}' fora de profile_levels; use {}",
            PROFILES.join(", ")
        )),
        None => Ok(json!(items)),
    }
}
