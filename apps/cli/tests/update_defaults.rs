//! Testes da troca dos valores desligados de fábrica no `vostok update` (SPEC-123, CT-01 a CT-03, RN-01).

mod common;

use std::fs;
use std::path::PathBuf;

use common::vostok_at;
use tempfile::TempDir;

const TASKS_YML: &str = "vostok/config/tasks.yml";
const SINGLE_ON: &str = "detail_single_pass: [mecanica, padrao]";
const SINGLE_OFF: &str = "detail_single_pass: []";
const MODEL_ON: &str = "detail_model_by_profile: true";
const MODEL_OFF: &str = "detail_model_by_profile: false";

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

fn set_line(workspace: &Workspace, from: &str, to: &str) {
    let content = workspace.read(TASKS_YML);
    assert!(
        content.lines().any(|line| line == from),
        "linha {from} ausente"
    );
    let swapped: Vec<&str> = content
        .lines()
        .map(|line| if line == from { to } else { line })
        .collect();
    workspace.write(TASKS_YML, &format!("{}\n", swapped.join("\n")));
}

fn has_line(workspace: &Workspace, wanted: &str) -> bool {
    workspace.read(TASKS_YML).lines().any(|line| line == wanted)
}

#[test]
fn ct01_package_ships_detail_values_on() {
    let workspace = installed();

    assert!(has_line(&workspace, SINGLE_ON));
    assert!(has_line(&workspace, MODEL_ON));
}

#[test]
fn ct02_update_swaps_the_factory_values_and_prints_both_lines() {
    let workspace = installed();
    set_line(&workspace, SINGLE_ON, SINGLE_OFF);
    set_line(&workspace, MODEL_ON, MODEL_OFF);

    let output = workspace.update();

    assert!(has_line(&workspace, SINGLE_ON));
    assert!(has_line(&workspace, MODEL_ON));
    assert!(output
        .contains("Configuração: detail_single_pass [] -> [mecanica, padrao] (valor de fábrica)"));
    assert!(
        output.contains("Configuração: detail_model_by_profile false -> true (valor de fábrica)")
    );
    assert!(output.contains("Harness atualizado"));
}

#[test]
fn ct02_second_update_swaps_nothing() {
    let workspace = installed();
    set_line(&workspace, SINGLE_ON, SINGLE_OFF);
    set_line(&workspace, MODEL_ON, MODEL_OFF);
    workspace.update();

    let output = workspace.update();

    assert!(!output.contains("Configuração: detail_"));
}

#[test]
fn ct03_update_keeps_the_chosen_single_pass_value() {
    let workspace = installed();
    set_line(&workspace, SINGLE_ON, "detail_single_pass: [mecanica]");
    set_line(&workspace, MODEL_ON, MODEL_OFF);

    let output = workspace.update();

    assert!(has_line(&workspace, "detail_single_pass: [mecanica]"));
    assert!(!output.contains("Configuração: detail_single_pass"));
    assert!(
        output.contains("Configuração: detail_model_by_profile false -> true (valor de fábrica)")
    );
}

#[test]
fn rn01_update_keeps_a_model_value_already_on() {
    let workspace = installed();
    set_line(&workspace, SINGLE_ON, SINGLE_OFF);

    let output = workspace.update();

    assert!(has_line(&workspace, SINGLE_ON));
    assert!(!output.contains("Configuração: detail_model_by_profile"));
}

#[test]
fn update_keeps_the_trailing_comment_of_a_swapped_line() {
    let workspace = installed();
    set_line(
        &workspace,
        SINGLE_ON,
        "detail_single_pass: []   # nota do projeto",
    );

    workspace.update();

    assert!(has_line(
        &workspace,
        "detail_single_pass: [mecanica, padrao]   # nota do projeto"
    ));
}
