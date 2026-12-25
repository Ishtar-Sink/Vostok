//! Versão do rollback mostrado (SPEC-107): `spec cancel` e `task cancel` com `--rollback` imprimem a
//! versão da lista, e o `--confirm` só desfaz com a versão atual.

mod common;

use std::fs;
use std::process::Command;

use assert_cmd::assert::Assert;
use common::approval::{approve_shown, shown_version, version_in};
use common::cancel_fixture::*;
use common::Project;

const SPEC_SHOW: &[&str] = &["spec", "cancel", "SPEC-001", "--rollback"];
const SPEC_CONFIRM: &[&str] = &["spec", "cancel", "SPEC-001", "--rollback", "--confirm"];
const SPEC_CONFIRMAR: &[&str] = &["spec", "cancel", "SPEC-001", "--rollback", "--confirmar"];
const TASK_SHOW: &[&str] = &["task", "cancel", "SPEC-001", "TASK-01", "--rollback"];
const TASK_CONFIRM: &[&str] = &[
    "task",
    "cancel",
    "SPEC-001",
    "TASK-01",
    "--rollback",
    "--confirm",
];
const NO_VERSION: &str = "Parar: a aprovação precisa da versão mostrada ao usuário";

/// Spec planejada com a TASK-01 em execução, o baseline no commit e, depois dele, `src/a.txt`
/// alterado e `src/b.txt` criado.
fn scenario() -> Project {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_spec(&project, "planned");
    let task = TaskSpec {
        id: "TASK-01",
        status: "in_progress",
        depends_on: &[],
        closes_after: &[],
        covers: &[],
    };
    write_task(&project, &task);
    set_mudar(
        &project,
        "TASK-01",
        &[("src/a.txt", "alterar"), ("src/b.txt", "criar")],
    );
    git_init(&project);
    let base = head(&project);
    set_state(&project, "TASK-01", "baseline_commit", &base);
    write_source(&project, "src/a.txt", "depois");
    write_source(&project, "src/b.txt", "novo");
    project
}

/// Commit das mudanças dos arquivos já rastreados, como um commit da onda depois da lista.
fn commit_tracked(project: &Project) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false", "commit", "-qam", "onda"])
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git commit");
}

fn run(project: &Project, args: &[&str]) -> Assert {
    project.vostok().args(args).assert()
}

fn stdout_of(assert: &Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn assert_applied(project: &Project) {
    assert_eq!(read_source(project, "src/a.txt"), "antes");
    assert!(!project.root().join("src/b.txt").exists());
}

/// Lista e confere a versão impressa e a dica `Para aplicar:` com ela, sem mudar nada.
fn assert_listed_with_version(project: &Project, show: &[&str], apply_hint: &str) {
    let before = snapshot(project);

    let stdout = stdout_of(&run(project, show).success());

    let version = version_in(&stdout);
    assert_eq!(version.len(), 12, "{stdout}");
    let tail = format!("Versão: {version}\nPara aplicar: {apply_hint} --version {version}\n");
    assert!(stdout.ends_with(&tail), "{stdout}");
    assert_eq!(shown_version(project, show), version);
    assert_eq!(snapshot(project), before);
}

/// Confirma sem versão e confere a recusa que aponta o comando da lista, sem mudar nada.
fn assert_needs_version(project: &Project, confirm: &[&str], show_command: &str) {
    let before = snapshot(project);

    let stdout = stdout_of(&run(project, confirm).code(1));

    let refusal = format!("{NO_VERSION}\nPróximo: {show_command}\n");
    assert!(stdout.contains(&refusal), "{stdout}");
    assert_eq!(snapshot(project), before);
}

/// Confirma com a versão velha e confere a recusa com a versão nova; devolve a versão nova.
fn assert_stale(project: &Project, confirm: &[&str], version: &str) -> String {
    let output = project
        .vostok()
        .args(confirm)
        .args(["--version", version])
        .assert()
        .code(1);
    let stdout = stdout_of(&output);
    let current = version_in(&stdout);
    assert_ne!(current, version, "{stdout}");
    let reason =
        format!("Parar: a versão {version} não é a atual; o conteúdo mudou depois de mostrado");
    assert!(stdout.contains(&reason), "{stdout}");
    let next = format!("Próximo: mostrar de novo ao usuário e aprovar com --version {current}");
    assert!(stdout.contains(&next), "{stdout}");
    current
}

#[test]
fn spec_rollback_list_prints_the_version_and_the_confirm_hint() {
    let project = scenario();
    let hint = "vostok spec cancel SPEC-001 --rollback --confirm";
    assert_listed_with_version(&project, SPEC_SHOW, hint);
}

#[test]
fn spec_rollback_confirm_with_the_shown_version_applies() {
    let project = scenario();

    let stdout = stdout_of(&approve_shown(&project, SPEC_SHOW, SPEC_CONFIRM).success());

    assert!(
        stdout.contains("Rollback aplicado na SPEC-001: 2 arquivo(s)."),
        "{stdout}"
    );
    assert_applied(&project);
}

#[test]
fn spec_rollback_confirm_without_version_is_refused() {
    let project = scenario();
    let show_command = "vostok spec cancel SPEC-001 --rollback";
    assert_needs_version(&project, SPEC_CONFIRM, show_command);
}

#[test]
fn spec_rollback_with_a_file_edited_after_the_list_is_refused() {
    let project = scenario();
    let version = shown_version(&project, SPEC_SHOW);
    write_source(&project, "src/a.txt", "editado");

    let current = assert_stale(&project, SPEC_CONFIRM, &version);

    assert_eq!(read_source(&project, "src/a.txt"), "editado");
    assert_eq!(read_source(&project, "src/b.txt"), "novo");
    assert_eq!(shown_version(&project, SPEC_SHOW), current);
}

#[test]
fn spec_rollback_with_a_file_committed_after_the_list_is_refused() {
    let project = scenario();
    let version = shown_version(&project, SPEC_SHOW);
    commit_tracked(&project);

    assert_stale(&project, SPEC_CONFIRM, &version);

    assert_eq!(read_source(&project, "src/a.txt"), "depois");
    assert_eq!(read_source(&project, "src/b.txt"), "novo");
}

#[test]
fn spec_rollback_with_a_file_removed_after_the_list_is_refused() {
    let project = scenario();
    let version = shown_version(&project, SPEC_SHOW);
    fs::remove_file(project.root().join("src/a.txt")).unwrap();

    assert_stale(&project, SPEC_CONFIRM, &version);

    assert!(!project.root().join("src/a.txt").exists());
    assert_eq!(read_source(&project, "src/b.txt"), "novo");
}

#[test]
fn spec_rollback_confirmar_alias_works_like_confirm() {
    let project = scenario();
    let show_command = "vostok spec cancel SPEC-001 --rollback";
    assert_needs_version(&project, SPEC_CONFIRMAR, show_command);

    let stdout = stdout_of(&approve_shown(&project, SPEC_SHOW, SPEC_CONFIRMAR).success());

    assert!(
        stdout.contains("Rollback aplicado na SPEC-001: 2 arquivo(s)."),
        "{stdout}"
    );
    assert_applied(&project);
}

#[test]
fn empty_rollback_confirms_without_version() {
    let project = scenario();
    write_source(&project, "src/a.txt", "antes");
    fs::remove_file(project.root().join("src/b.txt")).unwrap();
    let stale = [SPEC_CONFIRM, &["--version", "000000000000"]].concat();
    let cases = [
        (SPEC_CONFIRM, "da SPEC-001"),
        (&stale[..], "da SPEC-001"),
        (TASK_CONFIRM, "de TASK-01 da SPEC-001"),
    ];

    for (args, scope) in cases {
        let stdout = stdout_of(&run(&project, args).success());

        let empty = format!("Nenhum arquivo {scope} com mudança sem commit.");
        assert!(stdout.contains(&empty), "{stdout}");
        assert!(!stdout.contains("Versão:"), "{stdout}");
    }
}

#[test]
fn version_without_confirm_is_refused_by_the_parser() {
    let project = scenario();
    let before = snapshot(&project);

    for show in [SPEC_SHOW, TASK_SHOW] {
        let output = run(&project, &[show, &["--version", "000000000000"]].concat()).code(2);

        let stderr = String::from_utf8(output.get_output().stderr.clone()).unwrap();
        assert!(stderr.contains("--confirm"), "{stderr}");
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn task_rollback_list_prints_the_version_and_the_confirm_hint() {
    let project = scenario();
    let hint = "vostok task cancel SPEC-001 TASK-01 --rollback --confirm";
    assert_listed_with_version(&project, TASK_SHOW, hint);
}

#[test]
fn task_rollback_confirm_with_the_shown_version_applies() {
    let project = scenario();

    let stdout = stdout_of(&approve_shown(&project, TASK_SHOW, TASK_CONFIRM).success());

    assert!(
        stdout.contains("Rollback aplicado em TASK-01 da SPEC-001: 2 arquivo(s)."),
        "{stdout}"
    );
    assert_applied(&project);
}

#[test]
fn task_rollback_confirm_without_or_with_old_version_is_refused() {
    let project = scenario();
    let show_command = "vostok task cancel SPEC-001 TASK-01 --rollback";
    assert_needs_version(&project, TASK_CONFIRM, show_command);
    let version = shown_version(&project, TASK_SHOW);
    write_source(&project, "src/a.txt", "editado");

    assert_stale(&project, TASK_CONFIRM, &version);

    assert_eq!(read_source(&project, "src/a.txt"), "editado");
    assert_eq!(read_source(&project, "src/b.txt"), "novo");
}
