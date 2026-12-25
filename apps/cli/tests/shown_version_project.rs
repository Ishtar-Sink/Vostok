//! Versão da decomposição: quem a mostra imprime, e o `project approve` só aceita a atual.

mod common;

use std::fs;
use std::path::PathBuf;

use common::approval::{shown_version, version_in};
use common::Project;
use vostok::commands::shown_version::version_of;

const ID: &str = "PRJ-001";
const DECOMPOSITION: &str = "decomposicao.md";
const EMPTY_ROW: &str = "| - | - | - | - | - | - | - | - | - |";
const ROW: &str = "| P-01 | Spec P-01 | feature | objetivo | fronteira | RP-01 | - | 1 | - |";
const VALIDATE: [&str; 3] = ["project", "validate", ID];

fn project_file(project: &Project, file: &str) -> PathBuf {
    project.harness().join("work/projects").join(ID).join(file)
}

fn read(project: &Project, file: &str) -> String {
    fs::read_to_string(project_file(project, file)).expect("ler arquivo do projeto")
}

fn edit(project: &Project, file: &str, from: &str, to: &str) {
    let content = read(project, file);
    assert!(content.contains(from), "trecho ausente: {from}");
    fs::write(project_file(project, file), content.replacen(from, to, 1)).expect("gravar arquivo");
}

fn stdout_of(project: &Project, args: &[&str]) -> String {
    let output = project.vostok().args(args).assert().success();
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

/// Recusa do `project approve`: código 1, sem saída de erro; devolve a saída padrão.
fn refused(project: &Project, extra: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["project", "approve", ID])
        .args(extra)
        .assert()
        .code(1)
        .stderr("");
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

/// Projeto em draft com uma decomposição válida de uma spec.
fn draft_project() -> Project {
    let project = Project::new();
    stdout_of(&project, &["project", "new", "Loja"]);
    edit(&project, "projeto.md", "| - | - |", "| RP-01 | Requisito |");
    edit(&project, DECOMPOSITION, EMPTY_ROW, ROW);
    project
}

fn proposed_project() -> Project {
    let project = draft_project();
    stdout_of(&project, &["project", "mark-proposed", ID]);
    project
}

fn current_version(project: &Project) -> String {
    version_of(read(project, DECOMPOSITION).as_bytes())
}

fn draft_specs(project: &Project) -> usize {
    fs::read_dir(project.harness().join("work/specs/draft"))
        .map(|dir| {
            dir.flatten()
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md"))
                .count()
        })
        .unwrap_or(0)
}

fn snapshot(project: &Project) -> [String; 3] {
    ["projeto.md", "estado.yml", DECOMPOSITION].map(|file| read(project, file))
}

#[test]
fn validate_prints_the_same_version_in_different_folders() {
    let first = draft_project();
    let second = draft_project();
    let version = shown_version(&first, &VALIDATE);
    assert_eq!(version, current_version(&first));
    assert_eq!(shown_version(&second, &VALIDATE), version);
}

#[test]
fn mark_proposed_and_adjust_record_print_the_version() {
    let project = draft_project();
    let proposed = stdout_of(&project, &["project", "mark-proposed", ID]);
    let first = current_version(&project);
    assert_eq!(version_in(&proposed), first);
    edit(
        &project,
        DECOMPOSITION,
        "| objetivo |",
        "| outro objetivo |",
    );
    let adjusted = stdout_of(
        &project,
        &["project", "adjust", "record", ID, "objetivo revisto"],
    );
    let second = current_version(&project);
    assert_ne!(second, first);
    assert_eq!(version_in(&adjusted), second);
}

#[test]
fn approve_with_the_shown_version_creates_the_specs() {
    let project = proposed_project();
    let version = shown_version(&project, &VALIDATE);
    let out = stdout_of(&project, &["project", "approve", ID, "--version", &version]);
    assert!(
        out.contains("PRJ-001 aprovado: 1 specs criadas em draft"),
        "{out}"
    );
    assert_eq!(draft_specs(&project), 1);
    assert!(read(&project, "estado.yml").contains("status: approved"));
}

#[test]
fn approve_without_version_is_refused_and_writes_nothing() {
    let project = proposed_project();
    let before = snapshot(&project);
    assert_eq!(
        refused(&project, &[]),
        "Parar: a aprovação precisa da versão mostrada ao usuário\n\
         Próximo: vostok project validate PRJ-001\n"
    );
    assert_eq!(snapshot(&project), before);
    assert_eq!(draft_specs(&project), 0);
}

#[test]
fn approve_with_the_old_version_is_refused_after_a_change() {
    let project = proposed_project();
    let shown = shown_version(&project, &VALIDATE);
    edit(
        &project,
        DECOMPOSITION,
        "| objetivo |",
        "| outro objetivo |",
    );
    let current = current_version(&project);
    let before = snapshot(&project);
    assert_eq!(
        refused(&project, &["--version", &shown]),
        format!(
            "Versão: {current}\n\
             Parar: a versão {shown} não é a atual; o conteúdo mudou depois de mostrado\n\
             Próximo: mostrar de novo ao usuário e aprovar com --version {current}\n"
        )
    );
    assert_eq!(snapshot(&project), before);
    assert_eq!(draft_specs(&project), 0);
}

#[test]
fn approve_help_shows_the_version_option() {
    let project = Project::new();
    let help = stdout_of(&project, &["project", "approve", "--help"]);
    assert!(help.contains("--version <VERSION>"), "{help}");
}
