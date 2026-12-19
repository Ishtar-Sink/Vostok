//! Chave `questions.skills` de `config/main.yml`: padrão, catálogo e atualização (SPEC-105, RF-17, CT-13).

mod common;

use std::fs;

use common::{vostok_at, Project};
use tempfile::TempDir;
use vostok::commands::metrics::cursors::inline_list;
use vostok::settings_catalog::{self, EntryKind};
use vostok::settings_catalog_class::Level;
use vostok::support::config_get;

const SKILLS_COMMENT: &str = "\n# Skills que gravam as perguntas";

fn installed_main_yml() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "claude-code"])
        .assert()
        .success();
    let main_yml = dir.path().join("vostok/config/main.yml");
    (dir, main_yml)
}

fn update_output(dir: &TempDir) -> String {
    let output = vostok_at(dir.path())
        .arg("update")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn default_main_yml_lists_the_two_refinement_skills() {
    let project = Project::new();
    let value = config_get(
        &project.harness().join("config/main.yml"),
        "questions.skills",
    )
    .unwrap();
    assert_eq!(inline_list(&value), ["refine-spec", "refine-project"]);
}

#[test]
fn catalog_lists_questions_skills_as_an_essential_list_in_the_agents_category() {
    let entry = settings_catalog::find("main.questions.skills").expect("chave no catálogo");
    assert_eq!(entry.kind, EntryKind::List);
    assert_eq!(entry.file, "main.yml");
    assert_eq!(entry.category, "Agentes e modelos");
    assert_eq!(entry.level, Level::Essential);
    assert_eq!(entry.label, "Skills com perguntas no arquivo");
}

#[test]
fn update_adds_the_questions_skills_key() {
    let (dir, main_yml) = installed_main_yml();
    let content = fs::read_to_string(&main_yml).unwrap();
    let before = content.split(SKILLS_COMMENT).next().unwrap();
    fs::write(&main_yml, format!("{before}\n")).unwrap();
    assert!(!fs::read_to_string(&main_yml).unwrap().contains("questions"));

    let out = update_output(&dir);

    assert!(
        out.contains("Configuração acrescentada: config/main.yml: questions"),
        "{out}"
    );
    let value = config_get(&main_yml, "questions.skills").unwrap();
    assert_eq!(value, "[refine-spec, refine-project]");
}

#[test]
fn update_keeps_the_questions_skills_the_user_changed() {
    let (dir, main_yml) = installed_main_yml();
    let content = fs::read_to_string(&main_yml).unwrap();
    let changed = content.replace(
        "skills: [refine-spec, refine-project]",
        "skills: [adjust-spec]",
    );
    assert_ne!(changed, content);
    fs::write(&main_yml, changed).unwrap();

    let out = update_output(&dir);

    assert!(!out.contains("config/main.yml: questions"), "{out}");
    assert_eq!(
        config_get(&main_yml, "questions.skills").unwrap(),
        "[adjust-spec]"
    );
}
