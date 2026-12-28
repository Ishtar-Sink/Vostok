//! `vostok conduct run`: o commit da última onda, depois de o aval terminar (SPEC-112, TASK-03).

mod aval;
mod commit_fixture;
mod common;

use std::fs;

use aval::{conduct, conduct_grant};
use commit_fixture::{
    assert_field, assert_line, change, commit_rows, commits, edit_autonomy, field, foreign_task,
    git, message, repository, run, scene,
};
use common::advancing::{add_ready, ok, state_of, task_dir, write_task_folder, BASE};
use common::detail_fixture::{run as run_command, set_config, write_file};
use common::Project;

const TWO: [&str; 2] = ["TASK-01", "TASK-02"];

fn granted(messages: &[&str]) -> Project {
    let project = scene(&TWO);
    for (id, text) in TWO.iter().zip(messages) {
        message(&project, id, text);
    }
    conduct_grant(&project, "SPEC-001", "implemented");
    project
}

fn spec_text(project: &Project) -> String {
    let path = project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md");
    fs::read_to_string(path).unwrap()
}

#[test]
fn ct02_last_wave_finishes_and_commits_in_one_call() {
    let project = granted(&["feat: a", "feat: b"]);
    let stdout = run(&project, "SPEC-001", 0);
    assert!(
        spec_text(&project).contains("status: implemented"),
        "{stdout}"
    );
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
    assert_eq!(
        git(&project, &["status", "--porcelain", "a.txt", "b.txt"]),
        ""
    );
    assert_eq!(commit_rows(&project).len(), 2);
}

#[cfg(unix)]
#[test]
fn ct02_resume_after_the_recorded_end_commits_what_is_left() {
    let project = granted(&["feat: a", "feat: b"]);
    commit_fixture::refuse_b_until_released(&project);
    run(&project, "SPEC-001", 4);
    assert_eq!(commits(&project), ["feat: a"]);
    conduct(&project, &["next", "SPEC-001"]);
    assert!(spec_text(&project).contains("fim no ate:"));
    let rows = commit_rows(&project);

    write_file(&project, "liberar", "");
    run(&project, "SPEC-001", 0);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
    assert_eq!(commit_rows(&project), rows);
    run(&project, "SPEC-001", 0);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
}

/// A onda finalizada e parada na mensagem que falta, com o aval já terminado.
fn stopped_without_message() -> Project {
    let project = granted(&["feat: a"]);
    let stdout = run(&project, "SPEC-001", 3);
    assert_field(&stdout, "Parar: ", "sem mensagem de commit: TASK-02");
    assert!(commits(&project).is_empty());
    project
}

#[test]
fn last_wave_without_message_stops_for_the_agent() {
    let project = stopped_without_message();
    message(&project, "TASK-02", "feat: b");
    run(&project, "SPEC-001", 0);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
}

#[test]
fn revoked_aval_never_commits_the_last_wave() {
    let project = stopped_without_message();
    ok(
        &project,
        &["conduct", "revoke", "SPEC-001", "--motivo", "pare"],
    );
    message(&project, "TASK-02", "feat: b");
    run(&project, "SPEC-001", 1);
    assert!(commits(&project).is_empty());
}

#[test]
fn revoke_after_the_recorded_end_stops_the_last_commit() {
    let project = stopped_without_message();
    conduct(&project, &["next", "SPEC-001"]);
    assert!(spec_text(&project).contains("fim no ate:"));
    let revoke = ["revoke", "SPEC-001", "--motivo", "pare"];
    let (code, out, err) = conduct(&project, &revoke);
    assert_eq!(code, 0, "{out}{err}");
    assert!(spec_text(&project).contains("revogado_motivo: \"pare\""));
    message(&project, "TASK-02", "feat: b");
    run(&project, "SPEC-001", 1);
    assert!(commits(&project).is_empty());
    let (code, out, err) = conduct(&project, &revoke);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("SPEC-001 não está sob o aval"), "{err}");
}

#[test]
fn cb08_another_spec_blocks_the_last_commit_after_the_end() {
    let project = granted(&["feat: a", "feat: b"]);
    foreign_task(&project, "a.txt");
    let first = run(&project, "SPEC-001", 4);
    let reason = "a.txt também mudado pela SPEC-002/TASK-01, ainda aberta";
    assert_field(&first, "Parar: ", reason);
    assert_eq!(commits(&project), ["feat: b"]);
    assert!(spec_text(&project).contains("status: implemented"));
    let second = run(&project, "SPEC-001", 4);
    assert_eq!(field(&second, "Parar: "), field(&first, "Parar: "));
    assert_eq!(commit_rows(&project).len(), 1);
}

/// Roda `vostok <kind> autonomy revoke` e devolve o código e a saída de erro.
fn revoke_by_shortcut(project: &Project, kind: &str, id: &str) -> (bool, String) {
    let args = [kind, "autonomy", "revoke", id, "--motivo", "pare"];
    let (success, _, stderr) = run_command(project, &args);
    (success, stderr)
}

#[test]
fn spec_shortcut_revokes_after_the_recorded_end() {
    let project = stopped_without_message();
    conduct(&project, &["next", "SPEC-001"]);
    assert!(spec_text(&project).contains("fim no ate:"));
    let (success, err) = revoke_by_shortcut(&project, "spec", "SPEC-001");
    assert!(success, "{err}");
    message(&project, "TASK-02", "feat: b");
    run(&project, "SPEC-001", 1);
    assert!(commits(&project).is_empty());
    let (success, err) = revoke_by_shortcut(&project, "spec", "SPEC-001");
    assert!(!success);
    assert!(err.contains("a SPEC-001 não está sob o aval"), "{err}");
}

#[test]
fn project_shortcut_revokes_after_the_recorded_end() {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    aval::clear_project(&project);
    repository(&project);
    child_status(&project, 1, "refined", "planned");
    child_status(&project, 2, "approved", "planned");
    add_ready(&project, "TASK-01", &commit_fixture::on_wave(1), &BASE);
    change(&project, "TASK-01");
    ok(&project, &["commit", "check"]);
    conduct_grant(&project, "PRJ-001", "implemented");
    run(&project, "PRJ-001", 3);
    child_status(&project, 2, "planned", "implemented");
    // O projeto só grava o fim quando algo dele muda; no destino, o commit ainda sairia.
    let row = "| 2 | Outra API | SPEC-001 | SPEC-002 | leitura |";
    aval::add_row(
        &project,
        "PRJ-001",
        "correlacao.md",
        "Contratos entre specs",
        row,
    );
    conduct(&project, &["next", "PRJ-001"]);
    let state = project.harness().join("work/projects/PRJ-001/estado.yml");
    assert!(fs::read_to_string(state).unwrap().contains("fim no ate:"));
    let (success, err) = revoke_by_shortcut(&project, "project", "PRJ-001");
    assert!(success, "{err}");
    message(&project, "TASK-01", "feat: a");
    run(&project, "PRJ-001", 4);
    assert!(commits(&project).is_empty());
    let (success, err) = revoke_by_shortcut(&project, "project", "PRJ-001");
    assert!(!success);
    assert!(err.contains("o PRJ-001 não está sob o aval"), "{err}");
}

/// O `pre-commit` roda o script só no commit de `a.txt`, o primeiro.
#[cfg(unix)]
fn during_first_commit(script: &str) -> Project {
    let project = granted(&["feat: a", "feat: b"]);
    let hook = format!(
        "#!/bin/sh\nif git diff --cached --name-only | grep -qx a.txt; then {script}; fi\n"
    );
    commit_fixture::pre_commit(&project, &hook);
    project
}

#[cfg(unix)]
#[track_caller]
fn assert_only_the_first(project: &Project, reason: &str) {
    let stdout = run(project, "SPEC-001", 4);
    assert_field(&stdout, "Parar: ", reason);
    assert_eq!(commits(project), ["feat: a"]);
    assert_eq!(commit_rows(project).len(), 1);
}

#[cfg(unix)]
#[test]
fn revoke_during_the_first_commit_stops_the_second() {
    let bin = env!("CARGO_BIN_EXE_vostok");
    let project = during_first_commit(&format!(
        "env -u GIT_DIR -u GIT_INDEX_FILE \"{bin}\" conduct revoke SPEC-001 --motivo pare >&2"
    ));
    assert_only_the_first(&project, "o aval da SPEC-001 não vale mais");
    assert!(spec_text(&project).contains("revogado_motivo: \"pare\""));
}

#[cfg(unix)]
#[test]
fn rule_change_during_the_first_commit_stops_the_second() {
    let project = during_first_commit(
        "sed 's/max_decisions: 0/max_decisions: 9/' vostok/config/autonomy.yml > nova && mv nova vostok/config/autonomy.yml",
    );
    assert_only_the_first(&project, "a regra de confiança mudou");
}

#[test]
fn changed_rule_leaves_the_last_commit_to_the_user() {
    let project = stopped_without_message();
    edit_autonomy(&project, "max_decisions: 0", "max_decisions: 9");
    message(&project, "TASK-02", "feat: b");
    let stdout = run(&project, "SPEC-001", 4);
    assert_field(&stdout, "Parar: ", "a regra de confiança mudou");
    assert!(commits(&project).is_empty());
}

#[test]
fn task_concluded_before_the_aval_is_not_committed() {
    let project = scene(&["TASK-01"]);
    write_task_folder(&project, "TASK-02", &state_of("TASK-02", "done"), &BASE);
    let dir = task_dir("TASK-02");
    write_file(
        &project,
        &format!("{dir}/mudancas.json"),
        r#"{"base":"abc","reason":null,"files":[{"path":"b.txt"}]}"#,
    );
    write_file(
        &project,
        &format!("{dir}/registro.md"),
        "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-01-01T00:00:00Z | conclusão | done | x |\n",
    );
    change(&project, "TASK-02");
    message(&project, "TASK-01", "feat: a");
    conduct_grant(&project, "SPEC-001", "implemented");
    run(&project, "SPEC-001", 0);
    assert_eq!(commits(&project), ["feat: a"]);
    assert_eq!(
        git(&project, &["status", "--porcelain", "b.txt"]),
        "M b.txt"
    );
}

fn child_status(project: &Project, number: u32, from: &str, to: &str) {
    let child = format!("vostok/work/specs/refined/SPEC-00{number}-filha-{number}.md");
    let line = |status: &str| format!("\nstatus: {status}\n");
    commit_fixture::edit(project, &child, &line(from), &line(to));
}

#[test]
fn project_commits_the_child_before_the_next_spec() {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    aval::clear_project(&project);
    repository(&project);
    child_status(&project, 1, "refined", "planned");
    child_status(&project, 2, "approved", "planned");
    add_ready(&project, "TASK-01", &commit_fixture::on_wave(1), &BASE);
    message(&project, "TASK-01", "feat: a");
    change(&project, "TASK-01");
    aval::write_task(&project, "SPEC-002", "TASK-01", "approved", true);
    ok(&project, &["commit", "check"]);
    conduct_grant(&project, "PRJ-001", "implemented");
    let stdout = run(&project, "PRJ-001", 3);
    assert_line(&stdout, "Próximo: execute-task SPEC-002 onda 1");
    let commit = stdout.find("Commit: ").expect("linha Commit:");
    assert!(commit < stdout.find("Próximo: ").unwrap(), "{stdout}");
    assert_eq!(commits(&project), ["feat: a"]);
    assert_eq!(commit_rows(&project).len(), 1);
}
