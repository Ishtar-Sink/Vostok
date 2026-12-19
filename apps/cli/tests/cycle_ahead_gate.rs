//! `task evidence --antecipada` só com um `task check` aprovado para o código atual (SPEC-111, TASK-06).

mod common;

use common::closing::{add, record, start, state, FAILING, NO_BLOCK, PASSING, SPEC};
use common::detail_fixture::{run, set_config, write_file};
use common::Project;

const REFUSAL: &str = "a tarefa TASK-01 não tem um vostok task check aprovado para o código atual; rode vostok task check SPEC-001 TASK-01 e depois vostok task evidence SPEC-001 TASK-01 --antecipada; nada foi gerado";
const GENERATED: &str = "| evidências antecipadas | geradas |";

fn ahead(project: &Project, task: &str) -> (bool, String, String) {
    run(project, &["task", "evidence", SPEC, task, "--antecipada"])
}

fn check(project: &Project) -> bool {
    run(project, &["task", "check", SPEC, "TASK-01"]).0
}

fn started(verify: &str) -> Project {
    let project = common::closing::project("[]");
    add(&project, "TASK-01", verify);
    start(&project, "TASK-01");
    project
}

fn assert_refused(project: &Project) {
    let before = state(project, "TASK-01");
    let (ok, stdout, stderr) = ahead(project, "TASK-01");
    assert!(!ok, "{stdout}{stderr}");
    assert!(stderr.contains(REFUSAL), "{stderr}");
    assert_eq!(stdout, "");
    assert!(!record(project, "TASK-01").contains("evidências antecipadas"));
    assert_eq!(state(project, "TASK-01"), before);
}

#[test]
fn ahead_refuses_the_task_without_check() {
    assert_refused(&started(PASSING));
}

#[test]
fn ahead_refuses_the_task_with_a_failed_check() {
    let project = started(FAILING);
    assert!(!check(&project));
    assert_refused(&project);
}

#[test]
fn ahead_refuses_a_check_older_than_the_last_change() {
    let project = started(PASSING);
    write_file(&project, "novo.txt", "um\n");
    assert!(check(&project));
    write_file(&project, "novo.txt", "dois\n");
    assert_refused(&project);
}

#[test]
fn ahead_runs_with_a_current_check() {
    let project = started(PASSING);
    write_file(&project, "novo.txt", "um\n");
    assert_refused(&project);
    assert!(check(&project));
    let (ok, stdout, stderr) = ahead(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert!(record(&project, "TASK-01").contains(GENERATED));
}

#[test]
fn ahead_skips_the_gate_without_a_verification_block() {
    let project = common::closing::project("[]");
    add(&project, "TASK-01", PASSING);
    add(&project, "TASK-02", NO_BLOCK);
    start(&project, "TASK-01");
    start(&project, "TASK-02");
    assert_refused(&project);
    let (ok, stdout, stderr) = ahead(&project, "TASK-02");
    assert!(ok, "{stdout}{stderr}");
    assert!(record(&project, "TASK-02").contains(GENERATED));
}

#[test]
fn ahead_skips_the_gate_when_the_reuse_is_never() {
    let project = started(PASSING);
    assert_refused(&project);
    set_config(&project, "verification_reuse", "nunca");
    let (ok, stdout, stderr) = ahead(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert!(record(&project, "TASK-01").contains(GENERATED));
}

#[test]
fn ahead_keeps_the_status_refusal_for_a_task_not_running() {
    let project = common::closing::project("[]");
    add(&project, "TASK-01", PASSING);
    add(&project, "TASK-02", PASSING);
    start(&project, "TASK-01");
    common::closing::approve(&project, "TASK-02");
    assert_refused(&project);
    let (ok, stdout, stderr) = ahead(&project, "TASK-02");
    assert!(!ok, "{stdout}");
    assert!(
        stderr.contains("só roda com a tarefa em execução"),
        "{stderr}"
    );
    assert!(!stderr.contains("vostok task check"), "{stderr}");
}
