//! Testes das chaves do detalhamento no painel (SPEC-123, TASK-02).

mod common;

use std::fs;
use std::path::Path;

use common::Project;
use serde_json::{json, Value};
use vostok::harness::Harness;
use vostok::settings::*;
use vostok::settings_catalog::{self, EntryKind};

const TASKS: &str = "tasks.yml";
const SWITCHES: [&str; 2] = [
    "tasks.detail_by_dependency",
    "tasks.detail_model_by_profile",
];
const SINGLE_PASS: &str = "tasks.detail_single_pass";
const NUMBERS: [&str; 2] = [
    "tasks.detail_tasks_per_subagent",
    "tasks.detail_brief_window",
];

fn project() -> (Project, Harness) {
    let project = Project::new();
    let harness = Harness::locate(project.root()).expect("localizar o harness");
    (project, harness)
}

fn tasks_config(harness: &Harness) -> String {
    fs::read_to_string(harness.config_file(TASKS)).expect("ler a configuração")
}

fn line_of(content: &str, key: &str) -> String {
    let prefix = format!("{key}:");
    content
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("linha ausente: {key}"))
        .to_string()
}

fn write(harness: &Harness, values: Value) -> Result<CatalogReading, SettingsError> {
    let values = values
        .as_object()
        .expect("valores como objeto")
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let files = read_all_settings(harness).unwrap().files;
    write_all_settings(harness, &GeneralRequest { values, files })
}

fn without_lines(content: &str, keys: &[&str]) -> Vec<String> {
    content
        .lines()
        .filter(|line| !keys.iter().any(|key| line.starts_with(&format!("{key}:"))))
        .map(str::to_string)
        .collect()
}

#[test]
fn detail_catalog_lists_the_keys_in_the_agents_category() {
    let expected = [
        (SWITCHES[0], EntryKind::Bool),
        (SINGLE_PASS, EntryKind::List),
        (SWITCHES[1], EntryKind::Bool),
        (NUMBERS[0], EntryKind::Number),
        (NUMBERS[1], EntryKind::Number),
    ];
    for (key, kind) in expected {
        let entry = settings_catalog::find(key).unwrap_or_else(|| panic!("sem entrada: {key}"));
        assert_eq!(entry.kind, kind, "{key}");
        assert_eq!(entry.file, TASKS, "{key}");
        assert_eq!(entry.category, "Agentes e modelos", "{key}");
        assert!(!entry.structural, "{key}");
        assert!(entry.options.is_empty(), "{key}");
    }
}

#[test]
fn detail_catalog_covers_the_three_keys_of_the_package_config() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/harness/config/tasks.yml");
    let content = fs::read_to_string(path).expect("ler a configuração do pacote");
    let unknown = unknown_keys(TASKS, &content);
    for key in SWITCHES.iter().chain(&NUMBERS).chain(&[SINGLE_PASS]) {
        assert!(
            !unknown.contains(&key.to_string()),
            "{key} fora do catálogo"
        );
    }
}

#[test]
fn detail_reading_json_gives_switch_list_switch() {
    let (_project, harness) = project();
    let json = read_all_settings(&harness).unwrap().to_json();
    let keys = json["chaves"].as_array().expect("lista de chaves");
    let find = |name: &str| {
        keys.iter()
            .find(|item| item["chave"] == name)
            .unwrap_or_else(|| panic!("chave ausente: {name}"))
    };
    let expected = [
        (SWITCHES[0], "booleano"),
        (SINGLE_PASS, "lista"),
        (SWITCHES[1], "booleano"),
    ];
    for (key, kind) in expected {
        let item = find(key);
        assert_eq!(item["tipo"], kind, "{key}");
        assert_eq!(item["categoria"], "Agentes e modelos", "{key}");
    }
    assert!(find(SWITCHES[0])["valor"].is_boolean());
    assert!(find(SINGLE_PASS)["valor"].is_array());
    assert!(find(SWITCHES[1])["valor"].is_boolean());
}

#[test]
fn detail_write_toggles_the_switches_changing_only_their_lines() {
    let (_project, harness) = project();
    let before = tasks_config(&harness);
    let current = read_all_settings(&harness).unwrap();
    let model = current
        .keys
        .iter()
        .find(|item| item.key == SWITCHES[1])
        .and_then(|item| item.value.as_bool())
        .expect("valor booleano");
    write(&harness, json!({SWITCHES[0]: false, SWITCHES[1]: !model})).expect("gravar");
    let after = tasks_config(&harness);
    assert_eq!(
        line_of(&after, "detail_by_dependency"),
        "detail_by_dependency: false"
    );
    assert_eq!(
        line_of(&after, "detail_model_by_profile"),
        format!("detail_model_by_profile: {}", !model)
    );
    let keys = ["detail_by_dependency", "detail_model_by_profile"];
    assert_eq!(without_lines(&before, &keys), without_lines(&after, &keys));
}

#[test]
fn detail_write_single_pass_keeps_the_list_style() {
    let (_project, harness) = project();
    let reading =
        write(&harness, json!({SINGLE_PASS: ["mecanica", "julgamento"]})).expect("gravar");
    assert_eq!(
        line_of(&tasks_config(&harness), "detail_single_pass"),
        "detail_single_pass: [mecanica, julgamento]"
    );
    let value = reading
        .keys
        .iter()
        .find(|item| item.key == SINGLE_PASS)
        .map(|item| item.value.clone());
    assert_eq!(value, Some(json!(["mecanica", "julgamento"])));
    write(&harness, json!({SINGLE_PASS: []})).expect("gravar a lista vazia");
    assert_eq!(
        line_of(&tasks_config(&harness), "detail_single_pass"),
        "detail_single_pass: []"
    );
}

#[test]
fn detail_write_single_pass_refuses_a_profile_outside_profile_levels() {
    let (_project, harness) = project();
    let before = tasks_config(&harness);
    let result = write(&harness, json!({SINGLE_PASS: ["mecanica", "avancado"]}));
    let Err(SettingsError::Invalid(errors)) = result else {
        panic!("esperava Invalid, veio {result:?}");
    };
    assert_eq!(
        errors.get(SINGLE_PASS).map(String::as_str),
        Some("detail_single_pass tem o perfil 'avancado' fora de profile_levels; use mecanica, padrao, julgamento")
    );
    assert_eq!(tasks_config(&harness), before);
}

#[test]
fn attachment_limit_is_a_number_from_one_up() {
    const LIMIT: &str = "tasks.evidence_attachment_max_mb";
    let kind = settings_catalog::find(LIMIT).map(|entry| entry.kind);
    assert_eq!(kind, Some(EntryKind::Number));
    let (_project, harness) = project();
    let before = tasks_config(&harness);
    let result = write(&harness, json!({LIMIT: 0}));
    let Err(SettingsError::Invalid(errors)) = result else {
        panic!("esperava Invalid, veio {result:?}");
    };
    assert_eq!(
        errors.get(LIMIT).map(String::as_str),
        Some("o valor deve ser um número inteiro maior ou igual a 1")
    );
    assert_eq!(tasks_config(&harness), before);
    write(&harness, json!({LIMIT: 1})).expect("gravar o mínimo");
    assert_eq!(
        line_of(&tasks_config(&harness), "evidence_attachment_max_mb"),
        "evidence_attachment_max_mb: 1"
    );
}
