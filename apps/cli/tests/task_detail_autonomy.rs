//! Condução e aprovação em lote com tarefas a detalhar (SPEC-109, TASK-05).

mod common;

use std::process::Command;

use common::detail_fixture::*;
use common::Project;

fn grant(project: &Project, id: &str, ate: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", ate, "--motivo", "conduza",
        ])
        .assert()
        .success();
}

fn next(project: &Project, id: &str) -> (i32, String) {
    let output = project
        .vostok()
        .args(["spec", "autonomy", "next", id])
        .output()
        .unwrap();
    let mut text = String::from_utf8(output.stdout).unwrap();
    text.push_str(&String::from_utf8(output.stderr).unwrap());
    (output.status.code().unwrap_or(-1), text)
}

fn git(project: &Project, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn git_init(project: &Project) {
    git(project, &["init", "-q"]);
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "base"]);
}

fn wait_for_closer(project: &Project, id: &str, closer: &str) {
    set_state(project, id, "closes_after", &format!("[{closer}]"));
}

const SKIPPED: &str = "A detalhar, fora da aprovação: TASK-03, TASK-04, TASK-05, TASK-06";

#[test]
fn ct16_approve_all_leaves_out_the_tasks_to_detail() {
    let project = planned_six_tasks();
    let (ok, stdout, stderr) = run(
        &project,
        &["task", "approve", "validate", "SPEC-001", "--all"],
    );
    assert!(ok, "{stderr}");
    assert!(stdout.contains(SKIPPED), "{stdout}");
    let (ok, _, stderr) = run(
        &project,
        &["task", "approve", "approve", "SPEC-001", "--all"],
    );
    assert!(ok, "{stderr}");
    for id in ["TASK-01", "TASK-02"] {
        assert!(
            task_file(&project, id, "estado.yml").contains("status: approved"),
            "{id}"
        );
    }
    assert!(task_file(&project, "TASK-03", "estado.yml").contains("status: pending"));
    let (ok, _, _) = run(
        &project,
        &["task", "approve", "approve", "SPEC-001", "TASK-04"],
    );
    assert!(!ok);
    assert!(task_file(&project, "TASK-04", "estado.yml").contains("status: pending"));
}

#[test]
fn cb11_approve_all_with_only_tasks_to_detail_is_refused() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_status(&project, "TASK-02", "done");
    let (ok, _, stderr) = run(
        &project,
        &["task", "approve", "validate", "SPEC-001", "--all"],
    );
    assert!(!ok);
    assert!(
        stderr.contains("a spec SPEC-001 não tem tarefas com status 'pending'"),
        "{stderr}"
    );
    assert!(stderr.contains(SKIPPED), "{stderr}");
}

#[test]
fn ct17_approve_task_decision_passes_c6_with_tasks_to_detail() {
    let project = planned_six_tasks();
    grant(&project, "SPEC-001", "implemented");
    let (ok, _, stderr) = run(
        &project,
        &[
            "decision",
            "log",
            "SPEC-001",
            "Aprovar as detalhadas da onda 1",
            "--checks",
            "C1,C2,C3,C4,C5,C6",
            "--etapa",
            "approve-task",
            "--fonte",
            "RF-18",
        ],
    );
    assert!(ok, "{stderr}");
    assert!(!stderr.contains("(C6)"), "{stderr}");
    let (_, stdout, _) = run(&project, &["decision", "report", "SPEC-001"]);
    assert!(
        stdout.contains("Aprovar as detalhadas da onda 1"),
        "{stdout}"
    );
}

#[test]
fn ct18_next_details_the_ready_tasks_before_approval() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_status(&project, "TASK-02", "done");
    git_init(&project);
    grant(&project, "SPEC-001", "implemented");
    let (code, text) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("Próximo: adjust-task SPEC-001 TASK-03 TASK-04\n"),
        "{text}"
    );
    assert!(
        text.contains("a(s) tarefa(s) TASK-03, TASK-04 está(ão) pronta(s) para detalhar"),
        "{text}"
    );
    assert!(!text.contains("approve-task"), "{text}");
}

#[test]
fn ct19_cb12_task_with_open_dependency_does_not_hold_the_wave() {
    let project = planned_six_tasks();
    fill_task(&project, "TASK-04", "RF-04");
    set_status(&project, "TASK-02", "done");
    set_status(&project, "TASK-01", "executed");
    wait_for_closer(&project, "TASK-01", "TASK-05");
    git_init(&project);
    grant(&project, "SPEC-001", "implemented");
    let (_, text) = next(&project, "SPEC-001");
    assert!(
        text.contains("Próximo: approve-task SPEC-001 TASK-04\n"),
        "{text}"
    );
    assert!(!text.contains("TASK-03"), "{text}");
}

#[test]
fn ct19_cancelled_dependency_counts_as_closed() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "cancelled");
    set_status(&project, "TASK-02", "done");
    git_init(&project);
    grant(&project, "SPEC-001", "implemented");
    let (_, text) = next(&project, "SPEC-001");
    assert!(
        text.contains("Próximo: adjust-task SPEC-001 TASK-03 TASK-04\n"),
        "{text}"
    );
}

#[test]
fn ct20_conduct_spec_follows_the_adjust_task_gate() {
    let project = Project::new();
    let skill = std::fs::read_to_string(
        project
            .harness()
            .join("skills/default/conduct-spec/SKILL.md"),
    )
    .unwrap();
    for expected in [
        "Portão `adjust-task <SPEC_ID> <TASK_ID>...`",
        "caminho \"detalhar\" da skill `adjust-task`",
        "--etapa adjust-task",
        "version: \"1.5.0\"",
    ] {
        assert!(skill.contains(expected), "{expected}");
    }
    let gate = skill.find("Portão `adjust-task").unwrap();
    let start = skill
        .find("### 4. Seguir o laço do próximo portão")
        .unwrap();
    let end = skill.find("### 5.").unwrap();
    assert!(start < gate && gate < end);
}
