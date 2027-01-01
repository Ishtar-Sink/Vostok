//! A condução segue depois da decisão tomada no painel (SPEC-115, RF-40 e CT-27).
#![cfg(feature = "painel")]

mod aval;
mod common;

use aval::{conduct, conduct_grant};
use common::story_fixture::{
    decide, planned_stories, ready_story, set_statuses, spec_status, story_version,
};
use common::story_panel::{accept_body, action, decided, reject_body};
use common::Project;
use serde_json::{json, Value};

const DONE: [&str; 4] = ["TASK-01", "TASK-02", "TASK-05", "TASK-06"];
const WAITING: &str = "aguardando o aceite de SPEC-001/STO-01";
const RESUME: &str = "continue a condução da SPEC-001";

/// A spec com o aval, parada à espera do aceite da `STO-01`.
#[track_caller]
fn granted(project: &Project) {
    conduct_grant(project, "SPEC-001", "implemented");
    let (code, out, err) = conduct(project, &["next", "SPEC-001"]);
    assert_eq!(code, 4, "{out}{err}");
    assert!(out.contains(WAITING), "{out}");
}

fn waiting_project() -> Project {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    set_statuses(&project, &DONE, "done");
    granted(&project);
    project
}

#[track_caller]
fn accept_first(project: &Project) -> Value {
    let body = accept_body(&story_version(project, "STO-01"));
    decided(project, &action("STO-01", "aceitar"), &body)
}

#[track_caller]
fn conducted(project: &Project, command: &str, expected: i32) -> String {
    let (code, out, err) = conduct(project, &[command, "SPEC-001"]);
    println!("\nconduct {command} SPEC-001\ncódigo {code}\n{out}");
    assert_eq!(code, expected, "{out}{err}");
    out
}

#[track_caller]
fn assert_line(text: &str, line: &str) {
    assert!(text.lines().any(|found| found == line), "{line}\n{text}");
}

#[test]
fn ct27_accepted_story_releases_the_next_one() {
    let project = waiting_project();
    let reply = accept_first(&project);
    assert_eq!(reply["released"], json!(["STO-02"]));
    assert_eq!(reply["resume_phrase"], RESUME);
    let out = conducted(&project, "next", 0);
    assert_line(&out, "Próximo: approve-task SPEC-001 TASK-03 TASK-04");
}

#[test]
fn ct27_rejected_story_goes_to_the_correction() {
    let project = waiting_project();
    let version = story_version(&project, "STO-01");
    let body = reject_body(&version, "falta o total", &["TASK-02"]);
    let reply = decided(&project, &action("STO-01", "recusar"), &body);
    assert_eq!(reply["reopened"], json!(["TASK-02"]));
    assert_eq!(reply["resume_phrase"], RESUME);
    let out = conducted(&project, "run", 3);
    let line = "Parar: a TASK-02 está em in_progress; a execução ainda não terminou";
    assert_line(&out, line);
    assert!(!out.contains("aguardando o aceite"), "{out}");
}

#[test]
fn ct27_last_story_ends_the_aval() {
    let project = ready_story();
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    decide(&project, "STO-02", "accepted");
    spec_status(&project, "planned");
    granted(&project);
    let reply = accept_first(&project);
    assert_eq!(reply["spec_status"], "implemented");
    assert_eq!(reply["resume_phrase"], RESUME);
    let out = conducted(&project, "next", 1);
    let line = "Parar: o aval de SPEC-001 terminou: a SPEC-001 chegou a implemented";
    assert_line(&out, line);
}
