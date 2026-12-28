//! `vostok conduct run`: o commit da onda no portão `approve-commit` (SPEC-112, TASK-03).

mod aval;
mod commit_fixture;
mod common;

use aval::{conduct_grant, write_spec};
use commit_fixture::{
    assert_field, assert_line, change, commit_rows, commits, decisions, edit, edit_autonomy, field,
    foreign_baseline, foreign_quick, foreign_task, git, message, next_wave, on_wave, repository,
    run, scene, status,
};
use common::advancing::{add_ready, ok, state_with, task_dir, write_task_folder, Links, BASE};
use common::detail_fixture::write_file;
use common::Project;
use tempfile::TempDir;

const ALL_CHECKS: &str = "C1,C2,C3,C4,C5,C6";
const SOURCE: &str = "aval da SPEC-001; vostok conduct run";
const MESSAGE_STEP: &str = "vostok task commit message SPEC-001";

fn ready(ids: &[&str], messages: &[&str]) -> Project {
    let project = scene(ids);
    next_wave(&project);
    for (id, text) in ids.iter().zip(messages) {
        message(&project, id, text);
    }
    project
}

fn granted(ids: &[&str], messages: &[&str]) -> Project {
    let project = ready(ids, messages);
    conduct_grant(&project, "SPEC-001", "implemented");
    project
}

const THREE: [&str; 3] = ["TASK-01", "TASK-02", "TASK-03"];
const TWO: [&str; 2] = ["TASK-01", "TASK-02"];

#[test]
fn ct02_one_call_finishes_commits_and_stops_at_the_next_wave() {
    let project = granted(&THREE, &["feat: a", "feat: b", "feat: c"]);
    let stdout = run(&project, "SPEC-001", 3);
    for id in THREE {
        assert_eq!(status(&project, id), "done");
    }
    assert_eq!(commits(&project), ["feat: a", "feat: b", "feat: c"]);
    assert_line(
        &stdout,
        "Concluídas: TASK-01, TASK-02, TASK-03 (SPEC-001, onda 1)",
    );
    let hashes = git(&project, &["log", "--reverse", "--format=%h"]);
    let expected = [
        ("feat: a", THREE[0]),
        ("feat: b", THREE[1]),
        ("feat: c", THREE[2]),
    ];
    for (hash, (title, id)) in hashes.lines().skip(1).zip(expected) {
        assert_line(&stdout, &format!("Commit: {hash} {title} ({id})"));
    }
    assert_line(&stdout, "Próximo: execute-task SPEC-001 onda 2");
}

#[test]
fn ct05_shared_file_makes_one_combined_commit() {
    let project = scene(&THREE);
    next_wave(&project);
    write_file(
        &project,
        &format!("{}/execucao.md", task_dir("TASK-02")),
        "### Mudar\n\n- `a.txt` (alterar): muda.\n- `b.txt` (alterar): muda.\n",
    );
    message(&project, "TASK-01", "feat: a\n\nCo-Authored-By: A <a@a>");
    message(&project, "TASK-02", "fix: b\n\nCo-Authored-By: A <a@a>");
    message(&project, "TASK-03", "test: c");
    conduct_grant(&project, "SPEC-001", "implemented");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "test: c"]);
    let body = git(&project, &["log", "-1", "--skip=1", "--format=%B"]);
    assert_eq!(
        body.trim_end(),
        "feat: a\n\n- fix: b\n\nCo-Authored-By: A <a@a>"
    );
}

#[test]
fn ct06_lists_missing_documents_and_messages() {
    let project = granted(&TWO, &[]);
    for id in TWO {
        std::fs::remove_file(project.root().join(task_dir(id)).join("executivo.md")).unwrap();
    }
    let stdout = run(&project, "SPEC-001", 3);
    assert_field(&stdout, "Parar: ", "executivo.md");
    assert_field(
        &stdout,
        "Parar: ",
        "sem mensagem de commit: TASK-01, TASK-02",
    );
    assert!(commits(&project).is_empty());
}

#[test]
fn rf08_commit_without_message_commits_nothing() {
    let project = granted(&TWO, &["feat: a"]);
    let stdout = run(&project, "SPEC-001", 3);
    for id in TWO {
        assert_eq!(status(&project, id), "done");
    }
    assert_field(&stdout, "Parar: ", "sem mensagem de commit: TASK-02");
    assert_field(&stdout, "Próximo: ", MESSAGE_STEP);
    assert!(commits(&project).is_empty());

    message(&project, "TASK-02", "feat: b");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
}

#[test]
fn ct08_records_approval_finish_and_commit() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    run(&project, "SPEC-001", 3);
    let rows = decisions(&project);
    let finished = rows.iter().filter(|row| row.contains("| finish-task |"));
    assert_eq!(finished.count(), 1, "{rows:?}");
    let commit_rows = commit_rows(&project);
    assert_eq!(commit_rows.len(), 2, "{rows:?}");
    for (row, id) in commit_rows.iter().zip(TWO) {
        let expected =
            format!("| approve-commit | Commit da onda 1: {id} | {ALL_CHECKS} | {SOURCE} |");
        assert!(row.ends_with(&expected), "{row}");
    }
}

#[test]
fn rf04_task_aval_commits_its_task() {
    let project = ready(&["TASK-01"], &["feat: a"]);
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    run(&project, "SPEC-001/TASK-01", 0);
    assert_eq!(commits(&project), ["feat: a"]);
    let files = git(&project, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(files, "a.txt");
    let rows = commit_rows(&project);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("| TASK-01: Commit: TASK-01 |"), "{rows:?}");
}

#[test]
fn ct10_cb08_blocked_commit_cites_the_file_and_the_open_task() {
    let project = scene(&["TASK-01"]);
    edit(
        &project,
        &format!("{}/estado.yml", task_dir("TASK-01")),
        "wave: 1",
        "wave: 2",
    );
    let pending = state_with("TASK-03", "pending", &on_wave(3));
    write_task_folder(&project, "TASK-03", &pending, &BASE);
    let waits = Links {
        wave: Some(1),
        depends_on: &[],
        closes_after: &["TASK-03"],
    };
    add_ready(&project, "TASK-02", &waits, &BASE);
    write_file(
        &project,
        &format!("{}/execucao.md", task_dir("TASK-02")),
        "### Mudar\n\n- `a.txt` (alterar): muda.\n",
    );
    write_file(&project, "a.txt", "tres\n");
    message(&project, "TASK-01", "feat: a");
    ok(&project, &["commit", "check"]);
    conduct_grant(&project, "SPEC-001", "implemented");
    let first = run(&project, "SPEC-001", 3);
    let reason = "a.txt também mudado pela TASK-02, ainda aberta";
    assert_field(&first, "Parar: ", reason);
    assert_field(&first, "Próximo: ", "concluir a tarefa aberta");
    assert!(commits(&project).is_empty(), "{first}");
    let second = run(&project, "SPEC-001", 3);
    assert_eq!(field(&second, "Parar: "), field(&first, "Parar: "));
}

#[cfg(unix)]
#[test]
fn ct11_cb07_hook_refusal_keeps_the_first_commit() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    commit_fixture::refuse_b_until_released(&project);
    let stdout = run(&project, "SPEC-001", 4);
    assert_field(&stdout, "Parar: ", "hook recusou");
    assert_eq!(commits(&project), ["feat: a"]);

    write_file(&project, "liberar", "");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
    assert_eq!(commit_rows(&project).len(), 2);
}

#[test]
fn cb06_unreleased_commit_stops_for_the_user() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "solto"]);
    let stdout = run(&project, "SPEC-001", 4);
    assert_field(&stdout, "Parar: ", "commits sem liberação");
    assert_eq!(commits(&project), ["solto"]);
}

#[test]
fn ct23_external_push_is_never_done() {
    let project = ready(&TWO, &["feat: a", "feat: b"]);
    edit_autonomy(&project, "push: false", "push: true");
    let bare = TempDir::new().unwrap();
    let bare_path = bare.path().to_str().unwrap();
    git(&project, &["init", "-q", "--bare", bare_path]);
    git(&project, &["remote", "add", "origin", bare_path]);
    git(&project, &["push", "-q", "-u", "origin", "HEAD"]);
    let remote = ["--git-dir", bare_path, "log", "--all", "--format=%s"];
    let before = git(&project, &remote);
    conduct_grant(&project, "SPEC-001", "implemented");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
    assert_eq!(git(&project, &remote), before);
}

#[test]
fn cb08_open_task_of_another_spec_blocks_only_its_file() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    foreign_task(&project, "a.txt");
    let first = run(&project, "SPEC-001", 4);
    let reason = "a.txt também mudado pela SPEC-002/TASK-01, ainda aberta";
    assert_field(&first, "Parar: ", reason);
    assert_field(&first, "Próximo: ", "pedir a decisão dele");
    assert_eq!(commits(&project), ["feat: b"]);
    let rows = commit_rows(&project);
    assert_eq!(rows.len(), 1, "{rows:?}");

    let second = run(&project, "SPEC-001", 4);
    assert_eq!(field(&second, "Parar: "), field(&first, "Parar: "));
    assert_eq!(commits(&project), ["feat: b"]);
    assert_eq!(commit_rows(&project), rows);
}

#[test]
fn cb08_open_quick_task_blocks_its_file() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    foreign_quick(&project, "a.txt");
    let stdout = run(&project, "SPEC-001", 4);
    let reason = "a.txt também mudado pela QT-001, ainda aberta";
    assert_field(&stdout, "Parar: ", reason);
    assert_eq!(commits(&project), ["feat: b"]);
}

#[test]
fn open_task_of_another_spec_without_the_file_does_not_block() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    foreign_task(&project, "d.txt");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
}

#[test]
fn older_open_task_of_another_spec_does_not_claim_the_file() {
    let project = granted(&TWO, &["feat: a", "feat: b"]);
    foreign_baseline(&project, "d.txt");
    write_file(&project, "a.txt", "quatro\n");
    run(&project, "SPEC-001", 3);
    assert_eq!(commits(&project), ["feat: a", "feat: b"]);
}

#[test]
fn cb10_single_file_task_points_to_commit_apply() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_file(&project, "a.txt", "um\n");
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        "---\nid: TASK-01\nspec: SPEC-001\nstatus: done\nwave: 1\n---\n\n## Execução\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n",
    );
    repository(&project);
    change(&project, "TASK-01");
    ok(&project, &["commit", "check"]);
    conduct_grant(&project, "SPEC-001", "implemented");
    let stdout = run(&project, "SPEC-001", 3);
    assert_field(&stdout, "Parar: ", "arquivo único");
    assert_field(&stdout, "Próximo: ", "vostok task commit apply SPEC-001");
    assert!(commits(&project).is_empty());
}
