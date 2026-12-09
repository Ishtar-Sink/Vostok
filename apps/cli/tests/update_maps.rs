//! Testes da remoção, no vostok update, dos itens de mapa de skill que o required já carrega (SPEC-122, CT-01 a CT-05).

mod common;

use std::fs;
use std::path::PathBuf;

use common::vostok_at;
use tempfile::TempDir;

const CONTEXT_YML: &str = "vostok/config/context.yml";
const WRITING: &str = "rules/agent/writing.md";
const GLOSSARY: &str = "context/glossario.md";

struct Workspace {
    dir: TempDir,
}

impl Workspace {
    fn new() -> Self {
        Self {
            dir: TempDir::new().expect("criar pasta temporária"),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).expect("ler arquivo")
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("pasta pai")).expect("criar pasta");
        fs::write(path, content).expect("gravar arquivo");
    }

    fn update(&self) -> String {
        let output = vostok_at(self.dir.path())
            .arg("update")
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).expect("UTF-8")
    }
}

fn installed() -> Workspace {
    let workspace = Workspace::new();
    vostok_at(workspace.dir.path())
        .args(["init", "--yes", "--tools", "codex"])
        .assert()
        .success();
    workspace
}

fn map_items(workspace: &Workspace, skill: &str) -> Vec<String> {
    let content = workspace.read(CONTEXT_YML);
    let header = format!("  {skill}:");
    content
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .map_while(|line| line.strip_prefix("    - "))
        .map(str::to_string)
        .collect()
}

fn rules_validate(workspace: &Workspace) -> String {
    let output = vostok_at(workspace.dir.path())
        .args(["rules", "validate"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).expect("UTF-8")
}

/// Acrescenta `items` logo depois da linha que abre o mapa de `skill`.
fn add_map_items(workspace: &Workspace, skill: &str, items: &[&str]) {
    let content = workspace.read(CONTEXT_YML);
    let header = format!("\n  {skill}:\n");
    assert!(content.contains(&header), "mapa da skill {skill}");
    let lines: String = items.iter().map(|item| format!("    - {item}\n")).collect();
    let changed = content.replacen(&header, &format!("{header}{lines}"), 1);
    workspace.write(CONTEXT_YML, &changed);
}

fn removed_line(skill: &str, item: &str) -> String {
    format!("Configuração removida: config/context.yml: skills.{skill}.{item}")
}

fn add_repeated(workspace: &Workspace) {
    add_map_items(workspace, "approve-task", &[WRITING, GLOSSARY]);
    add_map_items(workspace, "adjust-task", &[WRITING, GLOSSARY]);
}

fn repeated_maps() -> Workspace {
    let workspace = installed();
    add_repeated(&workspace);
    workspace
}

#[test]
fn ct01_dedup_update_drops_the_repeated_items_from_two_maps() {
    let workspace = installed();
    let original = workspace.read(CONTEXT_YML);
    add_repeated(&workspace);
    let output = workspace.update();
    assert_eq!(workspace.read(CONTEXT_YML), original);
    assert_eq!(map_items(&workspace, "approve-task"), ["config/tasks.yml"]);
    assert_eq!(
        map_items(&workspace, "adjust-task"),
        [
            "config/tasks.yml",
            "skills/default/approve-plan/references/formatos.md"
        ]
    );
    for skill in ["approve-task", "adjust-task"] {
        for item in [WRITING, GLOSSARY] {
            let line = removed_line(skill, item);
            assert!(output.contains(&line), "{line}\n{output}");
        }
    }
}

#[test]
fn ct02_dedup_rules_validate_has_no_repeated_item_warning() {
    let workspace = repeated_maps();
    workspace.update();
    let output = rules_validate(&workspace);
    assert!(output.contains("Regras e mapa válidos."), "{output}");
    assert!(!output.contains("já está no required"), "{output}");
}

#[test]
fn ct03_dedup_keeps_an_item_with_a_similar_prefix() {
    let workspace = installed();
    add_map_items(
        &workspace,
        "approve-task",
        &["rules/agent-extra.md", WRITING],
    );
    let output = workspace.update();
    assert_eq!(
        map_items(&workspace, "approve-task"),
        ["rules/agent-extra.md", "config/tasks.yml"]
    );
    assert!(
        output.contains(&removed_line("approve-task", WRITING)),
        "{output}"
    );
    assert!(
        !output.contains("skills.approve-task.rules/agent-extra.md"),
        "{output}"
    );
}

#[test]
fn ct04_dedup_drops_a_commented_item_and_keeps_the_empty_map() {
    let workspace = installed();
    let content = workspace.read(CONTEXT_YML);
    let original = "  approve-task:\n    - config/tasks.yml\n";
    assert!(content.contains(original), "mapa da approve-task");
    let changed = content.replacen(
        original,
        "  approve-task:\n    - ./context/glossario.md # nota\n",
        1,
    );
    workspace.write(CONTEXT_YML, &changed);
    let output = workspace.update();
    assert!(
        workspace
            .read(CONTEXT_YML)
            .contains("\n  approve-task:\n  cancel-spec:\n"),
        "{}",
        workspace.read(CONTEXT_YML)
    );
    assert!(
        output.contains(&removed_line("approve-task", GLOSSARY)),
        "{output}"
    );
}

#[test]
fn ct05_dedup_second_update_changes_nothing() {
    let workspace = repeated_maps();
    workspace.update();
    assert_eq!(map_items(&workspace, "approve-task"), ["config/tasks.yml"]);
    let before = workspace.read(CONTEXT_YML);
    let output = workspace.update();
    assert_eq!(workspace.read(CONTEXT_YML), before);
    assert!(
        !output.contains("Configuração removida: config/context.yml: skills."),
        "{output}"
    );
}
