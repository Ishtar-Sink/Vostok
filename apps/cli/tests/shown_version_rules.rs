//! Versão das regras: o `rules preview` a imprime, e o `rules write` só grava com a atual.

mod common;

use std::fs;

use common::approval::{shown_version, version_in};
use common::Project;

const NEW_RULES: &str = "titulo: Api\nproposito: Regras da API.\n- Regra um.\n";

fn rules_file(project: &Project, content: &str) -> String {
    let path = project.root().join("regras.txt");
    fs::write(&path, content).expect("gravar o arquivo de regras");
    path.to_string_lossy().into_owned()
}

fn category(project: &Project, name: &str) -> Option<String> {
    let path = project.harness().join(format!("rules/project/{name}.md"));
    fs::read_to_string(path).ok()
}

fn stdout_of(project: &Project, args: &[&str]) -> String {
    let output = project.vostok().args(args).assert().success();
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

/// Recusa do `rules write`: código 1, sem saída de erro; devolve a saída padrão.
fn refused(project: &Project, name: &str, input: &str, extra: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["rules", "write", name, input])
        .args(extra)
        .assert()
        .code(1)
        .stderr("");
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

fn preview_version(project: &Project, name: &str, input: &str) -> String {
    shown_version(project, &["rules", "preview", name, input])
}

fn changed_text(shown: &str, current: &str) -> String {
    format!(
        "Versão: {current}\n\
         Parar: a versão {shown} não é a atual; o conteúdo mudou depois de mostrado\n\
         Próximo: mostrar de novo ao usuário e aprovar com --version {current}\n"
    )
}

#[test]
fn preview_prints_the_same_version_in_different_folders() {
    let first = Project::new();
    let second = Project::new();
    let version = preview_version(&first, "api", &rules_file(&first, NEW_RULES));
    let other = preview_version(&second, "api", &rules_file(&second, NEW_RULES));
    assert_eq!(other, version);
    assert_eq!(version.len(), 12);
    assert_eq!(category(&first, "api"), None);
}

#[test]
fn preview_version_changes_with_the_category_name_and_the_file() {
    let project = Project::new();
    let input = rules_file(&project, NEW_RULES);
    let version = preview_version(&project, "api", &input);
    assert_ne!(preview_version(&project, "banco", &input), version);
    let input = rules_file(&project, &format!("{NEW_RULES}- Regra dois.\n"));
    assert_ne!(preview_version(&project, "api", &input), version);
}

#[test]
fn write_with_the_shown_version_writes_the_category() {
    let project = Project::new();
    let input = rules_file(&project, NEW_RULES);
    let version = preview_version(&project, "api", &input);
    let out = stdout_of(
        &project,
        &["rules", "write", "api", &input, "--version", &version],
    );
    assert_eq!(out, "Categoria gravada: rules/project/api.md\n");
    let written = category(&project, "api").expect("categoria gravada");
    assert!(written.contains("[project/api-01]: Regra um."), "{written}");
}

#[test]
fn preview_without_change_still_shows_the_version_write_accepts() {
    let project = Project::new();
    let input = rules_file(&project, "remover: 1\n");
    let version = preview_version(&project, "language", &input);
    stdout_of(
        &project,
        &["rules", "write", "language", &input, "--version", &version],
    );
    let shown = stdout_of(&project, &["rules", "preview", "language", &input]);
    assert!(shown.starts_with("Nenhuma mudança.\n"), "{shown}");
    let version = version_in(&shown);
    let out = stdout_of(
        &project,
        &["rules", "write", "language", &input, "--version", &version],
    );
    assert_eq!(out, "Nenhuma mudança em rules/project/language.md.\n");
}

#[test]
fn write_without_version_is_refused_and_writes_nothing() {
    let project = Project::new();
    let input = rules_file(&project, NEW_RULES);
    assert_eq!(
        refused(&project, "api", &input, &[]),
        format!(
            "Parar: a aprovação precisa da versão mostrada ao usuário\n\
             Próximo: vostok rules preview api {input}\n"
        )
    );
    assert_eq!(category(&project, "api"), None);
}

#[test]
fn write_is_refused_after_the_category_changed_on_disk() {
    let project = Project::new();
    let input = rules_file(&project, "- Regra nova.\n");
    let shown = preview_version(&project, "language", &input);
    let path = project.harness().join("rules/project/language.md");
    let edited = format!("{}\nNota.\n", category(&project, "language").expect("ler"));
    fs::write(&path, &edited).expect("editar a categoria");
    let current = preview_version(&project, "language", &input);
    assert_eq!(
        refused(&project, "language", &input, &["--version", &shown]),
        changed_text(&shown, &current)
    );
    assert_eq!(category(&project, "language"), Some(edited));
}

#[test]
fn write_is_refused_after_the_rules_file_changed() {
    let project = Project::new();
    let input = rules_file(&project, NEW_RULES);
    let shown = preview_version(&project, "api", &input);
    let input = rules_file(&project, &format!("{NEW_RULES}- Regra dois.\n"));
    let current = preview_version(&project, "api", &input);
    assert_eq!(
        refused(&project, "api", &input, &["--version", &shown]),
        changed_text(&shown, &current)
    );
    assert_eq!(category(&project, "api"), None);
}

#[test]
fn write_help_shows_the_version_option() {
    let project = Project::new();
    let help = stdout_of(&project, &["rules", "write", "--help"]);
    assert!(help.contains("--version <VERSION>"), "{help}");
}
