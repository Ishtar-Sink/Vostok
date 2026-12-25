//! Testes do vostok task cancel: tarefa iniciada com arquivos sem commit e rollback por tarefa
//! (SPEC-119).

mod common;

use std::fs;

use common::cancel_fixture::*;
use common::{approval::approve_shown, failure_stderr, Project};

fn task<'a>(id: &'a str, status: &'a str) -> TaskSpec<'a> {
    TaskSpec {
        id,
        status,
        depends_on: &[],
        closes_after: &[],
        covers: &[],
    }
}

/// TASK-02 no status pedido e TASK-03 em execução, com o baseline no commit e os arquivos do Mudar
/// alterados depois dele: `src/a.txt` e `src/b.txt` da TASK-02, `src/c.txt` da TASK-03.
fn started(status: &str) -> Project {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_source(&project, "src/c.txt", "antes");
    write_spec(&project, "planned");
    write_task(&project, &task("TASK-01", "pending"));
    write_task(&project, &task("TASK-02", status));
    write_task(&project, &task("TASK-03", "in_progress"));
    set_mudar(
        &project,
        "TASK-02",
        &[("src/a.txt", "alterar"), ("src/b.txt", "criar")],
    );
    set_mudar(&project, "TASK-03", &[("src/c.txt", "alterar")]);
    git_init(&project);
    let base = head(&project);
    set_state(&project, "TASK-02", "baseline_commit", &base);
    set_state(&project, "TASK-03", "baseline_commit", &base);
    write_source(&project, "src/a.txt", "depois");
    write_source(&project, "src/b.txt", "novo");
    write_source(&project, "src/c.txt", "depois");
    project
}

fn rollback(project: &Project, confirm: bool) -> assert_cmd::assert::Assert {
    let show = ["task", "cancel", "SPEC-001", "TASK-02", "--rollback"];
    if !confirm {
        return project.vostok().args(show).assert();
    }
    approve_shown(project, &show, &[&show[..], &["--confirm"]].concat())
}

fn stdout_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.success().get_output().stdout.clone()).unwrap()
}

#[test]
fn cancel_rollback_started_task_with_uncommitted_files_is_refused() {
    for status in ["in_progress", "executed"] {
        let project = started(status);
        let before = snapshot(&project);

        let stderr = failure_stderr(
            project
                .vostok()
                .args(["task", "cancel", "SPEC-001", "TASK-02", "--motivo", "x"]),
        );

        assert!(stderr.contains(&format!("TASK-02 ({status})")), "{stderr}");
        assert!(
            stderr.contains("vostok task cancel SPEC-001 TASK-02 --rollback"),
            "{stderr}"
        );
        assert!(stderr.contains("nada foi alterado"), "{stderr}");
        assert_eq!(snapshot(&project), before);
    }
}

#[test]
fn cancel_rollback_started_task_without_changes_is_cancelled() {
    let project = started("in_progress");
    write_source(&project, "src/a.txt", "antes");
    fs::remove_file(project.root().join("src/b.txt")).unwrap();

    cancel(&project, &["TASK-02"], "x").success();

    assert!(state(&project, "TASK-02").contains("\nstatus: cancelled\n"));
}

#[test]
fn cancel_rollback_lists_only_the_cited_tasks() {
    let project = started("in_progress");
    let before = snapshot(&project);

    let stdout = stdout_of(rollback(&project, false));

    assert!(stdout.contains("`src/a.txt` (restaurar de "), "{stdout}");
    assert!(
        stdout.contains("`src/b.txt` (remover): TASK-02"),
        "{stdout}"
    );
    assert!(!stdout.contains("src/c.txt"), "{stdout}");
    let last = stdout.trim_end().lines().last().unwrap_or_default();
    let hint = "Para aplicar: vostok task cancel SPEC-001 TASK-02 --rollback --confirm --version ";
    assert!(last.starts_with(hint), "{stdout}");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cancel_rollback_confirm_undoes_only_the_cited_tasks_then_cancels() {
    let project = started("in_progress");

    let stdout = stdout_of(rollback(&project, true));

    assert!(
        stdout.contains("Rollback aplicado em TASK-02 da SPEC-001: 2 arquivo(s)."),
        "{stdout}"
    );
    assert_eq!(read_source(&project, "src/a.txt"), "antes");
    assert!(!project.root().join("src/b.txt").exists());
    assert_eq!(read_source(&project, "src/c.txt"), "depois");
    cancel(&project, &["TASK-02"], "x").success();
    assert!(state(&project, "TASK-02").contains("\nstatus: cancelled\n"));
}

#[test]
fn cancel_rollback_without_baseline_lists_the_file_outside() {
    let project = started("in_progress");
    set_state(&project, "TASK-02", "baseline_commit", "null");

    let stdout = stdout_of(rollback(&project, false));

    assert!(stdout.contains("Fora do rollback:"), "{stdout}");
    assert!(
        stdout.contains("a TASK-02 não tem baseline_commit"),
        "{stdout}"
    );
}

#[test]
fn cancel_rollback_confirm_requires_rollback() {
    let project = started("in_progress");

    let stderr = failure_stderr(project.vostok().args([
        "task",
        "cancel",
        "SPEC-001",
        "TASK-02",
        "--motivo",
        "x",
        "--confirmar",
    ]));

    assert!(stderr.contains("--rollback"), "{stderr}");
}
