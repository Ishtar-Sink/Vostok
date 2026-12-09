//! Testes da migração do item context do required no vostok update (RF-02, CT-02, CT-03, CB-09, CB-10)
//! e da troca dos itens movidos nos mapas de skill (SPEC-121, CT-01 a CT-06).

mod common;

use std::fs;
use std::path::PathBuf;

use common::vostok_at;
use tempfile::TempDir;

const CONTEXT_YML: &str = "vostok/config/context.yml";
const PLAN_OLD: &str = "skills/default/plan-tasks/SKILL.md";
const PLAN_NEW: &str = "skills/default/plan-tasks/references/formatos.md";
const TASK_OLD: &str = "skills/default/approve-plan/SKILL.md";
const TASK_NEW: &str = "skills/default/approve-plan/references/formatos.md";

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

/// Regrava o `required` com `block`, mantendo o resto do arquivo a partir de `skills:`.
fn set_required(workspace: &Workspace, block: &str) {
    let original = workspace.read(CONTEXT_YML);
    let skills = original.find("\nskills:").expect("chave skills") + 1;
    workspace.write(
        CONTEXT_YML,
        &format!("required:\n{block}\n{}", &original[skills..]),
    );
}

fn required(workspace: &Workspace) -> Vec<String> {
    vostok::support::config_list(&workspace.path(CONTEXT_YML), "required").expect("required")
}

#[test]
fn ct02_update_replaces_the_context_item_with_its_files() {
    let workspace = installed();
    workspace.write("vostok/context/dominio.md", "# Domínio\n");
    workspace.write("vostok/rules/project/proprio.md", "# Próprio\n");
    set_required(
        &workspace,
        "  - context\n  # item próprio do projeto\n  - rules/agent\n  - rules/project/proprio.md\n  - personas/coordenador.md\n",
    );
    let output = workspace.update();
    assert_eq!(
        required(&workspace),
        [
            "context/dominio.md",
            "context/glossario.md",
            "rules/agent",
            "rules/project/proprio.md",
            "personas/coordenador.md"
        ]
    );
    assert!(workspace
        .read(CONTEXT_YML)
        .contains("  - context/glossario.md\n  # item próprio do projeto\n"));
    assert!(workspace.path("vostok/context/skill-catalog.md").is_file());
    assert!(
        output.contains("Configuração removida: config/context.yml: required.context"),
        "{output}"
    );
    assert!(
        output.contains(
            "Configuração acrescentada: config/context.yml: required.context/glossario.md"
        ),
        "{output}"
    );
    assert!(!workspace.update().contains("required.context"));
}

#[test]
fn ct03_update_changes_only_the_required_with_the_context_item() {
    let with_item = installed();
    set_required(
        &with_item,
        "  - context\n  - rules/agent\n  - personas/coordenador.md\n",
    );
    let package = installed();
    set_required(
        &package,
        "  - context/glossario.md\n  - rules/agent\n  - personas/coordenador.md\n",
    );
    let own = installed();
    own.write("vostok/context/dominio.md", "# Domínio\n");
    set_required(
        &own,
        "  - context/dominio.md\n  - rules/agent\n  - personas/coordenador.md\n",
    );
    let package_before = package.read(CONTEXT_YML);
    let own_before = own.read(CONTEXT_YML);
    with_item.update();
    let package_output = package.update();
    let own_output = own.update();
    assert_eq!(
        required(&with_item),
        [
            "context/glossario.md",
            "rules/agent",
            "personas/coordenador.md"
        ]
    );
    assert_eq!(package.read(CONTEXT_YML), package_before);
    assert_eq!(own.read(CONTEXT_YML), own_before);
    assert!(
        !package_output.contains("required.context"),
        "{package_output}"
    );
    assert!(!own_output.contains("required.context"), "{own_output}");
    assert!(!required(&own).contains(&"context/glossario.md".to_string()));
}

#[test]
fn cb10_update_lists_only_the_files_that_exist_in_context() {
    let workspace = installed();
    workspace.write("vostok/context/sub/nota.md", "# Nota\n");
    workspace.write("vostok/context/.rascunho.md", "# Rascunho\n");
    set_required(&workspace, "  - context\n  - personas/coordenador.md\n");
    workspace.update();
    let items = required(&workspace);
    assert_eq!(
        items,
        [
            "context/glossario.md",
            "context/sub/nota.md",
            "personas/coordenador.md"
        ]
    );
    for item in items.iter().filter(|item| item.starts_with("context/")) {
        assert!(
            workspace.path(&format!("vostok/{item}")).is_file(),
            "{item}"
        );
    }
}

/// Troca no mapa de `skill` a primeira linha do item `from` por uma linha por item de `to`.
fn set_map_items(workspace: &Workspace, skill: &str, from: &str, to: &[&str]) {
    let content = workspace.read(CONTEXT_YML);
    let map = content
        .find(&format!("\n  {skill}:\n"))
        .expect("mapa da skill");
    let old_line = format!("    - {from}\n");
    let at = map + content[map..].find(&old_line).expect("item do mapa");
    let new_lines: String = to.iter().map(|item| format!("    - {item}\n")).collect();
    let changed = format!(
        "{}{new_lines}{}",
        &content[..at],
        &content[at + old_line.len()..]
    );
    workspace.write(CONTEXT_YML, &changed);
}

fn old_maps() -> Workspace {
    let workspace = installed();
    set_map_items(&workspace, "adjust-plan", PLAN_NEW, &[PLAN_OLD]);
    set_map_items(&workspace, "adjust-task", TASK_NEW, &[TASK_OLD]);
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

fn swap_line(kind: &str, skill: &str, item: &str) -> String {
    format!("Configuração {kind}: config/context.yml: skills.{skill}.{item}")
}

#[test]
fn ct01_update_swaps_the_moved_items_in_the_skill_maps() {
    let workspace = old_maps();
    let output = workspace.update();
    assert_eq!(
        map_items(&workspace, "adjust-plan"),
        ["config/tasks.yml", PLAN_NEW]
    );
    assert_eq!(
        map_items(&workspace, "adjust-task"),
        ["config/tasks.yml", TASK_NEW]
    );
    for line in [
        swap_line("removida", "adjust-plan", PLAN_OLD),
        swap_line("acrescentada", "adjust-plan", PLAN_NEW),
        swap_line("removida", "adjust-task", TASK_OLD),
        swap_line("acrescentada", "adjust-task", TASK_NEW),
    ] {
        assert!(output.contains(&line), "{line}\n{output}");
    }
}

#[test]
fn ct02_rules_validate_passes_after_the_swap() {
    let workspace = old_maps();
    workspace.update();
    let output = rules_validate(&workspace);
    assert!(output.contains("Regras e mapa válidos."), "{output}");
    assert!(!output.contains("acima do teto"), "{output}");
}

#[test]
fn ct03_swap_keeps_a_map_item_changed_by_the_project() {
    let workspace = old_maps();
    set_map_items(&workspace, "adjust-plan", PLAN_OLD, &["config/specs.yml"]);
    let output = workspace.update();
    assert_eq!(
        map_items(&workspace, "adjust-plan"),
        ["config/tasks.yml", "config/specs.yml"]
    );
    assert_eq!(
        map_items(&workspace, "adjust-task"),
        ["config/tasks.yml", TASK_NEW]
    );
    assert!(!output.contains("skills.adjust-plan."), "{output}");
}

#[test]
fn ct04_swap_keeps_the_new_item_once() {
    let workspace = installed();
    set_map_items(&workspace, "adjust-task", TASK_NEW, &[TASK_OLD, TASK_NEW]);
    let output = workspace.update();
    assert_eq!(
        map_items(&workspace, "adjust-task"),
        ["config/tasks.yml", TASK_NEW]
    );
    let removed = swap_line("removida", "adjust-task", TASK_OLD);
    assert!(output.contains(&removed), "{output}");
    assert!(
        !output.contains("Configuração acrescentada: config/context.yml: skills.adjust-task."),
        "{output}"
    );
}

#[test]
fn ct05_swap_changes_only_the_maps_of_the_table() {
    let workspace = old_maps();
    set_map_items(
        &workspace,
        "plan-tasks",
        "config/tasks.yml",
        &["config/tasks.yml", PLAN_OLD],
    );
    let output = workspace.update();
    assert_eq!(
        map_items(&workspace, "plan-tasks"),
        ["config/tasks.yml", PLAN_OLD]
    );
    assert_eq!(
        map_items(&workspace, "adjust-plan"),
        ["config/tasks.yml", PLAN_NEW]
    );
    assert!(!output.contains("skills.plan-tasks."), "{output}");
    assert!(!output.contains("required.skills/"), "{output}");
}

#[test]
fn ct06_second_update_swaps_nothing() {
    let workspace = old_maps();
    workspace.update();
    assert_eq!(
        map_items(&workspace, "adjust-plan"),
        ["config/tasks.yml", PLAN_NEW]
    );
    let before = workspace.read(CONTEXT_YML);
    let output = workspace.update();
    assert_eq!(workspace.read(CONTEXT_YML), before);
    assert!(!output.contains("skills.adjust-plan."), "{output}");
    assert!(!output.contains("skills.adjust-task."), "{output}");
}

#[test]
fn ct05_swap_keeps_the_old_item_in_the_required() {
    let workspace = old_maps();
    set_required(
        &workspace,
        "  - context/glossario.md\n  - rules/agent\n  - skills/default/plan-tasks/SKILL.md\n  - personas/coordenador.md\n",
    );
    let output = workspace.update();
    assert!(required(&workspace).iter().any(|item| item == PLAN_OLD));
    assert_eq!(
        map_items(&workspace, "adjust-plan"),
        ["config/tasks.yml", PLAN_NEW]
    );
    assert!(!output.contains("required.skills/"), "{output}");
}
