//! Campo `models.max_turns` das configurações (SPEC-124, CT-07).

mod common;

use std::collections::BTreeMap;

use common::Project;
use serde_json::json;
use vostok::harness::Harness;
use vostok::settings::*;

const EXPECTED: &str = "max_turns.qa: o valor deve ser um número inteiro de 1 a 500";

fn harness() -> (Project, Harness) {
    let project = Project::new();
    let harness = Harness::locate(project.root()).expect("localizar o harness");
    (project, harness)
}

fn write(harness: &Harness, value: &str) -> Result<CatalogReading, SettingsError> {
    let reading = read_all_settings(harness).expect("ler as configurações");
    let request = GeneralRequest {
        values: BTreeMap::from([("models.max_turns".to_string(), json!(value))]),
        files: reading.files.clone(),
    };
    write_all_settings(harness, &request)
}

#[test]
fn ct07_catalog_lists_max_turns_in_the_models_group() {
    let entry = vostok::settings_catalog::catalog()
        .iter()
        .find(|entry| entry.key == "models.max_turns")
        .expect("campo no catálogo");
    assert_eq!(entry.file, "models.yml");
    assert!(entry.help.contains("vostok update"));
    let (_project, harness) = harness();
    let reading = read_all_settings(&harness).expect("ler");
    assert!(reading
        .keys
        .iter()
        .any(|item| item.key == "models.max_turns"));
}

#[test]
fn ct07_invalid_turns_are_refused_with_the_persona_and_the_range() {
    let (_project, harness) = harness();
    let before = std::fs::read_to_string(harness.config_file("models.yml")).unwrap();
    for bad in ["abc", "0", "-5"] {
        match write(&harness, &format!("revisor: 30\nqa: {bad}")) {
            Err(SettingsError::Invalid(errors)) => {
                assert_eq!(errors["models.max_turns"], EXPECTED, "{bad}");
            }
            other => panic!("{bad}: esperava Invalid, veio {other:?}"),
        }
        assert_eq!(
            std::fs::read_to_string(harness.config_file("models.yml")).unwrap(),
            before
        );
    }
}

#[test]
fn ct07_valid_turns_are_saved() {
    let (_project, harness) = harness();
    write(&harness, "revisor: 45\nqa: 30").expect("gravar");
    let content = std::fs::read_to_string(harness.config_file("models.yml")).unwrap();
    assert!(
        content.contains("max_turns:\n  revisor: 45\n  qa: 30\n"),
        "{content}"
    );
}
