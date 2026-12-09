//! Testes da migração do item context do required no vostok update (RF-02, CT-02, CT-03, CB-09, CB-10).

mod common;

use std::fs;
use std::path::PathBuf;

use common::vostok_at;
use tempfile::TempDir;

const CONTEXT_YML: &str = "vostok/config/context.yml";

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
