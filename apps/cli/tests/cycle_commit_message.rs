//! Mensagem de commit guardada na tarefa e reunida no commit (SPEC-112, RF-06 e RF-07).

mod aval;
mod common;

use std::fs;
use std::path::PathBuf;

use aval::{snapshot, write_spec, write_task};
use common::Project;
use tempfile::TempDir;
use vostok::commands::cycle::commit_message::{combined, load, save, MESSAGE_FILE};

fn project() -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "approved", true);
    let folder = project.harness().join("work/tasks/SPEC-001/TASK-01");
    for name in ["verificacao.md", "criterios.md", "registro.md"] {
        fs::write(folder.join(name), "").unwrap();
    }
    project
}

fn record(project: &Project, ids: &[&str], message: &str) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(["task", "commit", "message"])
        .args(ids)
        .write_stdin(message)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn message_file(project: &Project) -> PathBuf {
    project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01")
        .join(MESSAGE_FILE)
}

fn assert_refused(project: &Project, ids: &[&str], message: &str, reasons: &[&str]) {
    let before = snapshot(project);
    let (code, out, err) = record(project, ids, message);
    assert_eq!(code, 1, "{out}{err}");
    for reason in reasons {
        assert!(err.contains(reason), "{err}");
    }
    assert_eq!(snapshot(project), before);
}

#[test]
fn ct07_valid_message_is_written_without_touching_the_approval() {
    let project = project();
    let before = snapshot(&project);

    let (code, out, err) = record(
        &project,
        &["SPEC-001", "TASK-01"],
        "feat(cli): x\n\ncorpo\n\nCo-Authored-By: A <a@a>\n\n\n",
    );

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.trim_end(), "Mensagem de commit da TASK-01 gravada.");
    assert_eq!(
        fs::read_to_string(message_file(&project)).unwrap(),
        "feat(cli): x\n\ncorpo\n\nCo-Authored-By: A <a@a>\n"
    );
    let mut after = snapshot(&project);
    after.remove(&message_file(&project));
    assert_eq!(after, before);
}

#[test]
fn ct07_empty_message_is_refused_and_nothing_is_written() {
    let project = project();
    for message in ["", "  \n\t\n"] {
        assert_refused(
            &project,
            &["SPEC-001", "TASK-01"],
            message,
            &["mensagem de commit vazia"],
        );
    }
}

#[test]
fn cb11_message_starting_with_a_blank_line_is_refused() {
    let project = project();
    assert_refused(
        &project,
        &["SPEC-001", "TASK-01"],
        "\nfeat: x\n",
        &["começa com linha em branco"],
    );
}

#[test]
fn cb10_single_file_task_is_refused() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    let folder = project.harness().join("work/tasks/SPEC-001");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("TASK-03.md"),
        "---\nid: TASK-03\nspec: SPEC-001\nstatus: done\n---\n",
    )
    .unwrap();
    assert_refused(
        &project,
        &["SPEC-001", "TASK-03"],
        "feat: x\n",
        &["arquivo único", "vostok task migrate SPEC-001"],
    );
}

#[test]
fn a_second_message_replaces_the_first() {
    let project = project();
    for message in ["feat: primeira\n", "fix: segunda\n"] {
        let (code, out, err) = record(&project, &["SPEC-001", "TASK-01"], message);
        assert_eq!(code, 0, "{out}{err}");
    }
    assert_eq!(
        fs::read_to_string(message_file(&project)).unwrap(),
        "fix: segunda\n"
    );
}

#[test]
fn quick_task_takes_only_its_id() {
    let project = Project::new();
    project
        .vostok()
        .args(["task", "new", "Ajuste", "--request", "pedido"])
        .assert()
        .success();

    let (code, out, err) = record(&project, &["QT-001"], "fix: avulsa\n");

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        fs::read_to_string(project.harness().join("work/tasks/QT-001/commit.txt")).unwrap(),
        "fix: avulsa\n"
    );
    assert_refused(
        &project,
        &["QT-001", "TASK-01"],
        "fix: x\n",
        &["recebe só o ID dela"],
    );
}

#[test]
fn unknown_task_is_refused() {
    assert_refused(
        &project(),
        &["SPEC-001", "TASK-09"],
        "feat: x\n",
        &["tarefa TASK-09 não encontrada em SPEC-001"],
    );
}

fn messages(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[test]
fn combined_keeps_a_single_message_as_is() {
    let message = "feat: a\n\ncorpo\nem duas linhas\n\nRefs: 1";
    assert_eq!(combined(&messages(&[message])), Some(message.to_string()));
}

#[test]
fn combined_lists_the_other_titles_and_joins_trailers() {
    let result = combined(&messages(&[
        "feat: a\n\ncorpo a\n\nCo-Authored-By: A <a@a>",
        "fix: b\n\nCo-Authored-By: A <a@a>\nRefs: 12",
        "test: c",
    ]));
    assert_eq!(
        result.as_deref(),
        Some("feat: a\n\n- fix: b\n- test: c\n\nCo-Authored-By: A <a@a>\nRefs: 12")
    );
}

#[test]
fn combined_without_trailers_ends_at_the_list() {
    let result = combined(&messages(&[
        "feat: a\n\nNota: fica no corpo\nmais texto",
        "fix: b",
    ]));
    assert_eq!(result.as_deref(), Some("feat: a\n\n- fix: b"));
    assert_eq!(combined(&[]), None);
}

#[test]
fn load_ignores_missing_or_invalid_messages() {
    let dir = TempDir::new().unwrap();
    assert_eq!(load(dir.path()).unwrap(), None);

    fs::write(dir.path().join(MESSAGE_FILE), "\nfeat: x").unwrap();
    assert_eq!(load(dir.path()).unwrap(), None);

    let single_file = dir.path().join("TASK-03.md");
    fs::write(&single_file, "x").unwrap();
    assert_eq!(load(&single_file).unwrap(), None);

    save(dir.path(), "feat: x\n\n").unwrap();
    assert_eq!(load(dir.path()).unwrap().as_deref(), Some("feat: x"));
}
