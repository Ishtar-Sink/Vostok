//! Condução autônoma com tarefa cancelada: a cancelada conta como fechada (SPEC-119, RF-12).

mod common;

use std::fs;
use std::path::PathBuf;

use common::Project;

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) -> PathBuf {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}-x.md"));
    fs::write(
        &file,
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
    file
}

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

fn write_task(project: &Project, task: &str, status: &str, wave: u32, closes_after: &str) {
    let folder = project.harness().join("work/tasks/SPEC-001").join(task);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("estado.yml"),
        format!(
            "id: {task}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: []\ncloses_after: [{closes_after}]\nstatus: {status}\nwave: {wave}\n"
        ),
    )
    .unwrap();
    fs::write(folder.join("execucao.md"), "### Mudar\n\n").unwrap();
}

fn planned_project() -> Project {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    project
}

fn assert_gate(project: &Project, id: &str, expected: &str) {
    let (code, out) = next(project, id);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("Próximo: {expected}\n")), "{out}");
    assert!(out.contains("Motivo: "), "{out}");
}

fn assert_stop(project: &Project, id: &str, expected: &str) {
    let (code, out) = next(project, id);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("Parar: {expected}")), "{out}");
    assert!(!out.contains("Erro:"), "{out}");
}

#[test]
fn task_cancel_autonomy_next_goes_past_a_cancelled_task() {
    let project = planned_project();
    write_task(&project, "TASK-01", "done", 1, "");
    write_task(&project, "TASK-02", "cancelled", 1, "");
    write_task(&project, "TASK-03", "pending", 2, "");

    assert_gate(&project, "SPEC-001", "approve-task SPEC-001 TASK-03");
}

#[test]
fn task_cancel_autonomy_next_finishes_the_task_that_closes_after_a_cancelled_one() {
    let project = planned_project();
    write_task(&project, "TASK-01", "executed", 1, "TASK-02");
    write_task(&project, "TASK-02", "cancelled", 1, "");

    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");
}

#[test]
fn task_cancel_autonomy_next_stops_when_every_task_is_closed() {
    let project = planned_project();
    write_task(&project, "TASK-01", "done", 1, "");
    write_task(&project, "TASK-02", "cancelled", 1, "");

    assert_stop(
        &project,
        "SPEC-001",
        "nenhum passo a dar: todas as tarefas da SPEC-001 estão done ou cancelled",
    );
}

#[test]
fn task_cancel_autonomy_next_without_the_cancelled_key_uses_the_default() {
    let project = planned_project();
    write_task(&project, "TASK-01", "done", 1, "");
    write_task(&project, "TASK-02", "cancelled", 1, "");
    write_task(&project, "TASK-03", "pending", 2, "");

    let config = project.harness().join("config/tasks.yml");
    let text = fs::read_to_string(&config).unwrap().replacen(
        "  done: done\n",
        "  done: done\n  cancelled: cancelled\n",
        1,
    );
    assert!(text.contains("  cancelled: cancelled"));
    let kept: String = text
        .lines()
        .filter(|line| !line.starts_with("  cancelled:"))
        .map(|line| format!("{line}\n"))
        .collect();
    fs::write(&config, kept).unwrap();

    assert_gate(&project, "SPEC-001", "approve-task SPEC-001 TASK-03");
}
