//! Testes do vostok task cancel: recusas sem alterar nenhum arquivo (SPEC-119).

mod common;

use std::fs;

use common::cancel_fixture::*;
use common::{failure_stderr, Project};

fn task<'a>(id: &'a str, status: &'a str) -> TaskSpec<'a> {
    TaskSpec {
        id,
        status,
        depends_on: &[],
        closes_after: &[],
        covers: &[],
    }
}

/// Spec planejada com TASK-01, TASK-02 e TASK-03 pendentes e sem dependências.
fn three_tasks() -> Project {
    let project = Project::new();
    write_spec(&project, "planned");
    for id in ["TASK-01", "TASK-02", "TASK-03"] {
        write_task(&project, &task(id, "pending"));
    }
    project
}

/// Roda o cancelamento com `args`, confere a falha sem mudança na árvore e devolve o stderr.
fn refused(project: &Project, args: &[&str]) -> String {
    let before = snapshot(project);
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["task", "cancel", "SPEC-001"])
            .args(args),
    );
    assert_eq!(snapshot(project), before, "{stderr}");
    assert!(stderr.contains("nada foi alterado"), "{stderr}");
    stderr
}

#[test]
fn cancel_refuses_done_and_cancelled_tasks() {
    let project = three_tasks();
    set_state(&project, "TASK-01", "status", "done");
    set_state(&project, "TASK-02", "status", "cancelled");

    let done = refused(&project, &["TASK-01", "--motivo", "x"]);
    let cancelled = refused(&project, &["TASK-02", "--motivo", "x"]);

    assert!(done.contains("a TASK-01 está done"), "{done}");
    assert!(
        cancelled.contains("a TASK-02 está cancelled"),
        "{cancelled}"
    );
}

#[test]
fn cancel_refuses_an_empty_reason() {
    let project = three_tasks();
    let expected = "o cancelamento precisa do motivo em --motivo";

    let blank = refused(&project, &["TASK-03", "--motivo", "  "]);
    let missing = refused(&project, &["TASK-03"]);

    assert!(blank.contains(expected), "{blank}");
    assert!(missing.contains(expected), "{missing}");
}

#[test]
fn cancel_refuses_unknown_or_foreign_task_ids() {
    let project = three_tasks();
    let other = project.harness().join("work/tasks/SPEC-002");
    fs::create_dir_all(&other).unwrap();
    fs::rename(
        project.harness().join("work/tasks/SPEC-001/TASK-03"),
        other.join("TASK-04"),
    )
    .unwrap();

    let unknown = refused(&project, &["TASK-02", "TASK-09", "--motivo", "x"]);
    let foreign = refused(&project, &["TASK-04", "--motivo", "x"]);

    assert!(
        unknown.contains("tarefa TASK-09 não encontrada em SPEC-001"),
        "{unknown}"
    );
    assert!(state(&project, "TASK-02").contains("\nstatus: pending\n"));
    assert!(
        foreign.contains("tarefa TASK-04 não encontrada em SPEC-001"),
        "{foreign}"
    );
}

#[test]
fn cancel_refuses_dependents_outside_the_list() {
    let project = three_tasks();
    set_state(&project, "TASK-03", "depends_on", "[TASK-02]");
    let depends = refused(&project, &["TASK-02", "--motivo", "x"]);
    set_state(&project, "TASK-03", "depends_on", "[]");
    set_state(&project, "TASK-03", "closes_after", "[TASK-02]");
    let closes = refused(&project, &["TASK-02", "--motivo", "x"]);

    assert!(depends.contains("TASK-03 (de TASK-02)"), "{depends}");
    assert!(closes.contains("TASK-03 (de TASK-02)"), "{closes}");
    cancel(&project, &["TASK-02", "TASK-03"], "x").success();
    assert!(state(&project, "TASK-02").contains("\nstatus: cancelled\n"));
    assert!(state(&project, "TASK-03").contains("\nstatus: cancelled\n"));
}

#[test]
fn cancel_ignores_dependents_already_cancelled() {
    let project = three_tasks();
    set_state(&project, "TASK-03", "status", "cancelled");
    set_state(&project, "TASK-03", "depends_on", "[TASK-02]");

    cancel(&project, &["TASK-02"], "x").success();

    assert!(state(&project, "TASK-02").contains("\nstatus: cancelled\n"));
}

#[test]
fn cancel_refuses_when_every_task_would_be_cancelled() {
    let project = three_tasks();
    let all = refused(
        &project,
        &["TASK-01", "TASK-02", "TASK-03", "--motivo", "x"],
    );
    set_state(&project, "TASK-01", "status", "cancelled");
    let rest = refused(&project, &["TASK-02", "TASK-03", "--motivo", "x"]);

    assert!(all.contains("vostok spec cancel"), "{all}");
    assert!(rest.contains("vostok spec cancel"), "{rest}");
}

#[test]
fn cancel_refuses_a_spec_outside_planned() {
    let project = three_tasks();
    write_spec(&project, "implemented");
    let implemented = refused(&project, &["TASK-03", "--motivo", "x"]);
    fs::remove_file(
        project
            .harness()
            .join("work/specs/refined/SPEC-001-exemplo.md"),
    )
    .unwrap();
    let missing = refused(&project, &["TASK-03", "--motivo", "x"]);

    assert!(
        implemented.contains("só tarefas de spec planned são canceladas"),
        "{implemented}"
    );
    assert!(
        missing.contains("spec SPEC-001 não encontrada"),
        "{missing}"
    );
}
