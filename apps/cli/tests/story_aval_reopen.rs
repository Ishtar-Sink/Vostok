//! O aval da história volta quando uma tarefa dela é reaberta (SPEC-115, RF-21, RF-26 e CB-30).

mod aval;
mod common;

use aval::{conduct, conduct_grant};
use common::cancel_fixture::{git_init, set_state};
use common::finalize_light;
use common::story_fixture::{ready_story, set_statuses, story_file};
use common::Project;

const FIRST: &str = "SPEC-001/STO-01";
const TASKS: [&str; 2] = ["TASK-01", "TASK-02"];
const REFUSE_PRINT: [&str; 8] = [
    "task",
    "evidence",
    "SPEC-001",
    "TASK-02",
    "--rejected",
    "EV-01",
    "--motivo",
    "cor",
];
const REJECT: [&str; 8] = [
    "story",
    "reject",
    "SPEC-001",
    "STO-01",
    "--reason",
    "falta o total",
    "--tasks",
    "TASK-01",
];

fn aval_status(project: &Project) -> (i32, String) {
    let (code, stdout, _) = conduct(project, &["status", FIRST]);
    (code, stdout)
}

/// A história pronta, com o fim do aval dela gravado pela condução.
fn ended_aval() -> Project {
    let project = ready_story();
    set_statuses(&project, &TASKS, "in_progress");
    conduct_grant(&project, FIRST, "done");
    set_statuses(&project, &TASKS, "done");
    git_init(&project);
    let (code, stdout, stderr) = conduct(&project, &["next", FIRST]);
    assert_eq!(code, 4, "{stdout}\n{stderr}");
    let (code, stdout) = aval_status(&project);
    assert_eq!(code, 1);
    assert!(stdout.contains("a STO-01 chegou a done"), "{stdout}");
    project
}

#[track_caller]
fn assert_active(project: &Project) {
    let (code, stdout) = aval_status(project);
    assert_eq!(code, 0, "{stdout}");
    assert!(
        stdout.starts_with("Aval ativo: story SPEC-001/STO-01"),
        "{stdout}"
    );
}

#[test]
fn cb30_refused_print_revives_the_story_aval() {
    let project = ended_aval();
    finalize_light::passes(&project, &REFUSE_PRINT);
    assert_active(&project);
}

#[test]
fn cb30_story_reject_revives_the_story_aval() {
    let project = ended_aval();
    finalize_light::passes(&project, &REJECT);
    assert_active(&project);
    let file = story_file(&project, "STO-01");
    assert!(file.contains("  - result: rejected\n"), "{file}");
}

#[test]
fn cb30_user_revoked_aval_stays_revoked() {
    let project = ended_aval();
    let (code, _, stderr) = conduct(&project, &["revoke", FIRST, "--motivo", "pare"]);
    assert_eq!(code, 0, "{stderr}");
    finalize_light::passes(&project, &REJECT);
    let (code, stdout) = aval_status(&project);
    assert_eq!(code, 1);
    assert!(stdout.contains("foi revogado"), "{stdout}");
}

#[test]
fn rf26_task_added_after_the_end_asks_for_a_new_aval() {
    let project = ended_aval();
    set_state(&project, "TASK-03", "story", "STO-01");
    let (code, stdout, stderr) = conduct(&project, &["run", FIRST]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    let again = "novo aval: vostok conduct propose SPEC-001/STO-01";
    assert!(stdout.contains(again), "{stdout}");
    assert!(!stdout.contains("relatório das decisões"), "{stdout}");
}
