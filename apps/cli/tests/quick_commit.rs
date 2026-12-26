//! Commit da tarefa avulsa (SPEC-108, TASK-04).

mod aval;
mod common;
mod quick_fixture;

use std::process::Command;

use aval::conduct_grant;
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, assert_line, exits, finish_quick, quick_project, run};

const PROPOSE: [&str; 4] = ["task", "commit", "propose", "QT-001"];
const MESSAGE: &str = "feat: muda\n";

fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(project.root())
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn finished() -> Project {
    let project = quick_project("pending");
    finish_quick(&project);
    project
}

/// Versão da proposta, tirada do comando sugerido na linha `Próximo:` ou da linha `Versão: `.
fn version_in(stdout: &str) -> String {
    stdout
        .split_once("--versao ")
        .map(|(_, rest)| rest)
        .or_else(|| stdout.split_once("Versão: ").map(|(_, rest)| rest))
        .and_then(|rest| rest.split_whitespace().next())
        .expect("versão na proposta")
        .to_string()
}

fn apply(project: &Project, version: &str) -> (i32, String, String) {
    let args = [
        "task", "commit", "apply", "QT-001", "--commit", "1", "--versao", version,
    ];
    run(project, &args, MESSAGE)
}

#[test]
fn apply_commits_only_the_quick_files() {
    let project = finished();
    write_file(&project, "b.txt", "solto\n");
    let (stdout, _) = exits(&project, &PROPOSE, 4);
    assert_has(&stdout, "Commit 1: QT-001");
    assert_has(&stdout, "- a.txt");
    assert_has(&stdout, "b.txt: fora dos commits propostos");
    let old = version_in(&stdout);
    write_file(&project, "a.txt", "tres\n");
    let (code, _, stderr) = apply(&project, &old);
    assert_eq!(code, 1);
    assert_has(
        &stderr,
        "rode vostok task commit propose QT-001; nada foi commitado",
    );
    let (stdout, _) = exits(&project, &PROPOSE, 4);
    let (code, _, stderr) = apply(&project, &version_in(&stdout));
    assert_eq!(code, 0, "{stderr}");
    let committed = git(&project, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(committed, "a.txt");
}

#[test]
fn propose_refuses_file_shared_with_open_spec_task() {
    let project = finished();
    aval::write_spec(&project, "SPEC-001", "planned");
    aval::write_task(&project, "SPEC-001", "TASK-02", "in_progress", true);
    let head = git(&project, &["rev-parse", "HEAD"]);
    let state = aval::state_text(&project, "SPEC-001", "TASK-02");
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
        &format!("{state}baseline_commit: {head}\n"),
    );
    let (stdout, _) = exits(&project, &PROPOSE, 3);
    assert_line(
        &stdout,
        "Bloqueado: QT-001: a.txt também mudado pela SPEC-001/TASK-02, ainda aberta",
    );
    assert_line(
        &stdout,
        "Próximo: concluir a SPEC-001/TASK-02 e repetir vostok task commit propose QT-001",
    );
}

#[test]
fn proposal_under_the_quick_aval_does_not_wait_for_the_user() {
    let project = quick_project("pending");
    conduct_grant(&project, "QT-001", "done");
    finish_quick(&project);
    let (stdout, _) = exits(&project, &PROPOSE, 0);
    let next = stdout
        .lines()
        .find(|line| line.starts_with("Próximo: "))
        .expect("linha Próximo:");
    assert!(
        next.starts_with("Próximo: vostok task commit apply QT-001 --commit 1 --versao"),
        "{next}"
    );
    let (code, _, stderr) = apply(&project, &version_in(&stdout));
    assert_eq!(code, 0, "{stderr}");
}
