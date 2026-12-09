//! Testes do vostok task cancel: cancelamento aceito, saída e `task status` (SPEC-119).

mod common;

use std::fs;

use common::cancel_fixture::*;
use common::Project;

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

fn stdout_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.success().get_output().stdout.clone()).unwrap()
}

fn task_files(project: &Project, id: &str) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let folder = project.harness().join("work/tasks/SPEC-001").join(id);
    snapshot(project)
        .into_iter()
        .filter(|(path, _)| path.starts_with(&folder))
        .collect()
}

/// TASK-03 cobre RF-05 e RF-06, e a TASK-02 cobre RF-06.
fn undelivered_scenario() -> Project {
    let project = three_tasks();
    write_task(
        &project,
        &TaskSpec {
            covers: &["RF-06"],
            ..task("TASK-02", "pending")
        },
    );
    write_task(
        &project,
        &TaskSpec {
            covers: &["RF-05", "RF-06"],
            ..task("TASK-03", "pending")
        },
    );
    project
}

#[test]
fn cancel_pending_task_records_status_date_reason_and_row() {
    let project = three_tasks();
    let others = [
        task_files(&project, "TASK-01"),
        task_files(&project, "TASK-02"),
    ];
    let spec = spec_text(&project);

    let stdout = stdout_of(cancel(&project, &["TASK-03"], "Serviço externo fora do ar"));

    let state = state(&project, "TASK-03");
    assert!(state.contains("\nstatus: cancelled\n"), "{state}");
    assert!(
        state.contains("\ncancel_reason: \"Serviço externo fora do ar\"\n"),
        "{state}"
    );
    let date = state
        .lines()
        .find_map(|line| line.strip_prefix("cancelled_at: "))
        .unwrap_or_default();
    assert_eq!(date.len(), 20, "{state}");
    assert!(date.ends_with('Z'), "{state}");
    let record = record(&project, "TASK-03");
    assert!(
        record.contains("| cancelamento | cancelled | Serviço externo fora do ar |"),
        "{record}"
    );
    assert!(
        stdout.contains("Tarefas de SPEC-001 canceladas: TASK-03 (status 'cancelled')."),
        "{stdout}"
    );
    assert_eq!(task_files(&project, "TASK-01"), others[0]);
    assert_eq!(task_files(&project, "TASK-02"), others[1]);
    assert_eq!(spec_text(&project), spec);
}

#[test]
fn cancel_accepts_the_english_option_names() {
    let project = three_tasks();

    project
        .vostok()
        .args(["task", "cancel", "SPEC-001", "TASK-03", "--reason", "x"])
        .assert()
        .success();

    assert!(state(&project, "TASK-03").contains("\nstatus: cancelled\n"));
}

#[test]
fn cancel_lists_ids_without_delivery_and_open_tasks() {
    let project = undelivered_scenario();

    let stdout = stdout_of(cancel(&project, &["TASK-03"], "Serviço externo fora do ar"));

    assert!(
        stdout.contains("IDs sem entrega por cancelamento: RF-05."),
        "{stdout}"
    );
    assert!(
        stdout.contains("Tarefas não canceladas e não concluídas: TASK-01, TASK-02."),
        "{stdout}"
    );
    assert!(
        !stdout.lines().any(|line| line.contains("RF-06")),
        "{stdout}"
    );
}

#[test]
fn cancel_last_open_task_marks_the_spec_implemented() {
    let project = three_tasks();
    set_state(&project, "TASK-01", "status", "done");
    set_state(&project, "TASK-02", "status", "done");

    let stdout = stdout_of(cancel(&project, &["TASK-03"], "fora do ar"));

    assert!(
        stdout.contains("IDs sem entrega por cancelamento: nenhum."),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "Tarefas não canceladas e não concluídas: nenhuma. Spec marcada como 'implemented'."
        ),
        "{stdout}"
    );
    let spec = spec_text(&project);
    assert!(spec.contains("\nstatus: implemented\n"), "{spec}");
    let history = spec
        .lines()
        .find(|line| line.starts_with("status_history:"))
        .unwrap_or_default();
    assert!(history.contains("implemented"), "{spec}");
}

#[test]
fn cancel_blocked_and_queued_tasks_leave_the_queue() {
    let project = three_tasks();
    set_state(&project, "TASK-02", "status", "blocked");
    set_state(&project, "TASK-02", "waiting_on", "[TASK-01]");
    set_state(&project, "TASK-02", "waiting_reason", "\"espera\"");
    set_state(&project, "TASK-03", "status", "queued");

    cancel(&project, &["TASK-02", "TASK-03"], "fora do ar").success();

    let blocked = state(&project, "TASK-02");
    assert!(blocked.contains("\nstatus: cancelled\n"), "{blocked}");
    assert!(blocked.contains("\nwaiting_on: []\n"), "{blocked}");
    let queued = state(&project, "TASK-03");
    assert!(queued.contains("\nstatus: cancelled\n"), "{queued}");
}

#[test]
fn cancel_single_file_task_writes_the_front_matter() {
    let project = Project::new();
    write_spec(&project, "planned");
    for id in ["TASK-01", "TASK-02", "TASK-03"] {
        write_single_task(&project, &task(id, "pending"));
    }

    cancel(&project, &["TASK-03"], "fora do ar").success();

    let text =
        fs::read_to_string(project.harness().join("work/tasks/SPEC-001/TASK-03.md")).unwrap();
    let (front, body) = text[4..].split_once("\n---\n").unwrap();
    assert!(front.contains("\nstatus: cancelled"), "{text}");
    assert!(front.contains("\ncancelled_at: "), "{text}");
    assert!(front.contains("\ncancel_reason: "), "{text}");
    assert!(body.contains("| cancelamento | cancelled |"), "{text}");
}

#[test]
fn cancel_status_shows_the_cancelled_tasks_and_undelivered_ids() {
    let project = undelivered_scenario();
    let before = stdout_of(
        project
            .vostok()
            .args(["task", "status", "SPEC-001"])
            .assert(),
    );
    assert!(!before.contains("Canceladas da"), "{before}");
    cancel(&project, &["TASK-03"], "Serviço externo fora do ar").success();

    let stdout = stdout_of(
        project
            .vostok()
            .args(["task", "status", "SPEC-001"])
            .assert(),
    );

    let row = stdout
        .lines()
        .find(|line| line.starts_with("| TASK-03 | Tarefa"))
        .unwrap_or_default();
    assert!(row.ends_with("| cancelled |"), "{stdout}");
    assert!(stdout.contains("### Canceladas da SPEC-001"), "{stdout}");
    assert!(
        stdout.contains("| TASK-03 | Serviço externo fora do ar |"),
        "{stdout}"
    );
    assert!(
        stdout.contains("IDs sem entrega por cancelamento: RF-05."),
        "{stdout}"
    );
}
