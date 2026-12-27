//! Chaves do detalhamento das tarefas no catálogo do painel (SPEC-123 e SPEC-130).

use serde_json::{json, Value};

use crate::models::PROFILES;
use crate::settings_catalog::{boolean, list, number, yaml, CatalogEntry, MAIN, TASKS};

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

pub const CODE_MAX_LINES: CatalogEntry = number(
    "tasks.detail_code_max_lines",
    TASKS,
    "Linhas de código no roteiro",
    "Máximo de linhas de um bloco de código no roteiro da tarefa. 0 desliga o limite.",
);

pub const SUMMARY_MAX_CHARS: CatalogEntry = yaml(
    "tasks.summary_max_chars",
    TASKS,
    "Tamanho do resumo da tarefa",
    "Máximo de caracteres do resumo: plan para o que vai mudar e done para o que ficou pronto.",
);

pub const PASS_MARKS: CatalogEntry = list(
    "tasks.test_pass_marks",
    TASKS,
    "Marcas de teste que passou",
    "Textos que marcam, na saída de um comando, o teste que passou.",
);

pub const FAIL_MARKS: CatalogEntry = list(
    "tasks.test_fail_marks",
    TASKS,
    "Marcas de teste que falhou",
    "Textos que marcam, na saída de um comando, o teste que falhou.",
);

pub const SKIP_MARKS: CatalogEntry = list(
    "tasks.test_skip_marks",
    TASKS,
    "Marcas de teste pulado",
    "Textos que marcam, na saída de um comando, o teste que não rodou.",
);

pub const REVIEW_CODE: CatalogEntry = boolean(
    "main.review.code",
    MAIN,
    "Revisão do código",
    "Revisa o código pronto de cada tarefa antes das evidências.",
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
