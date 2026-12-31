//! Estados das histórias, a da vez e a lista (SPEC-115, RF-11, RF-13, CT-09, CB-09 e CB-10).

mod common;

use common::cancel_fixture::set_state;
use common::detail_fixture::run;
use common::story_fixture::{
    created_with_stories, created_without_stories, decide, planned_stories, set_statuses,
    story_file, write_story,
};
use common::Project;
use serde_json::Value;

const LIST: [&str; 3] = ["story", "list", "SPEC-001"];

fn list(project: &Project) -> String {
    let (ok, stdout, stderr) = run(project, &LIST);
    assert!(ok, "{stdout}{stderr}");
    stdout
}

fn json(project: &Project) -> Value {
    let (ok, stdout, stderr) = run(project, &[&LIST[..], &["--json"]].concat());
    assert!(ok, "{stdout}{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

/// O estado de cada história, na ordem do mapa, e a da vez.
#[track_caller]
fn assert_board(project: &Project, states: [&str; 2], current: Option<&str>) {
    let board = json(project);
    let stories = board["historias"].as_array().unwrap();
    let found: Vec<(&str, &str)> = stories
        .iter()
        .map(|story| {
            let text = |key: &str| story[key].as_str().unwrap();
            (text("id"), text("estado"))
        })
        .collect();
    assert_eq!(found, [("STO-01", states[0]), ("STO-02", states[1])]);
    assert_eq!(board["da_vez"].as_str(), current, "{board}");
    for story in stories {
        let is_current = story["id"].as_str() == current;
        assert_eq!(story["da_vez"], is_current, "{story}");
    }
}

/// As duas histórias, com a segunda à espera da primeira.
fn dependent() -> Project {
    let project = created_with_stories();
    let content = story_file(&project, "STO-02");
    assert!(content.contains("depends_on: []"), "{content}");
    let content = content.replace("depends_on: []", "depends_on: [STO-01]");
    write_story(&project, "STO-02", &content);
    project
}

#[test]
fn ct09_list_text_of_a_new_spec() {
    let project = created_with_stories();
    assert_eq!(
        list(&project),
        "SPEC-001: 2 histórias\n\
         1. STO-01 Exportar: a fazer; 0 de 2 tarefas fechadas (TASK-01, TASK-02); depende de -\n\
         2. STO-02 Agendar: a fazer; 0 de 2 tarefas fechadas (TASK-03, TASK-04); depende de -\n\
         Da vez: STO-01\n\
         Próximo: vostok story show SPEC-001 STO-01\n"
    );
    let story = &json(&project)["historias"][1];
    let expected = serde_json::json!({
        "id": "STO-02", "titulo": "Agendar", "ordem": 2, "estado": "planned",
        "tarefas": ["TASK-03", "TASK-04"], "fechadas": 0, "total": 2,
        "depende_de": [], "da_vez": false,
    });
    assert_eq!(story, &expected);
}

#[test]
fn ct09_started_story_takes_the_turn() {
    let project = created_with_stories();
    set_state(&project, "TASK-03", "status", "in_progress");
    assert_board(&project, ["planned", "in_progress"], Some("STO-02"));
    set_state(&project, "TASK-03", "status", "queued");
    assert_board(&project, ["planned", "planned"], Some("STO-01"));
}

#[test]
fn ct09_story_goes_from_ready_to_accepted_and_rejected() {
    let project = created_with_stories();
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    assert_board(&project, ["ready", "planned"], Some("STO-02"));
    decide(&project, "STO-01", "accepted");
    assert_board(&project, ["accepted", "planned"], Some("STO-02"));
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    decide(&project, "STO-02", "rejected");
    set_state(&project, "TASK-04", "status", "in_progress");
    assert_board(&project, ["accepted", "rejected"], Some("STO-02"));
    assert!(list(&project).contains("STO-02 Agendar: em correção; 1 de 2 tarefas fechadas"));
    set_state(&project, "TASK-04", "status", "done");
    assert_board(&project, ["accepted", "ready"], None);
}

#[test]
fn rf13_voided_acceptance_is_ready_again() {
    let project = created_with_stories();
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    decide(&project, "STO-01", "voided");
    assert_board(&project, ["ready", "planned"], Some("STO-02"));
}

#[test]
fn rf13_acceptance_with_an_open_task_does_not_hold() {
    let project = created_with_stories();
    set_state(&project, "TASK-01", "status", "done");
    decide(&project, "STO-01", "accepted");
    assert_board(&project, ["in_progress", "planned"], Some("STO-01"));
}

#[test]
fn rf13_blocked_task_keeps_the_story_open() {
    let project = created_with_stories();
    set_state(&project, "TASK-01", "status", "blocked");
    assert_board(&project, ["in_progress", "planned"], Some("STO-01"));
}

#[test]
fn rf13_dependent_story_is_held_until_the_acceptance() {
    let project = dependent();
    assert_board(&project, ["planned", "held"], Some("STO-01"));
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    assert_board(&project, ["ready", "held"], None);
    let text = list(&project);
    let end = "Da vez: -\nPróximo: vostok story show SPEC-001 STO-01\n";
    assert!(text.ends_with(end), "{text}");
    assert!(text.contains("STO-02 Agendar: à espera de aceite; 0 de 2 tarefas fechadas (TASK-03, TASK-04); depende de STO-01\n"), "{text}");
    decide(&project, "STO-01", "accepted");
    assert_board(&project, ["accepted", "planned"], Some("STO-02"));
}

#[test]
fn rf13_story_waiting_to_close_does_not_hold_the_turn() {
    let project = created_with_stories();
    set_statuses(&project, &["TASK-01"], "executed");
    set_statuses(&project, &["TASK-02"], "done");
    set_state(&project, "TASK-01", "closes_after", "[TASK-03]");
    assert_board(&project, ["in_progress", "planned"], Some("STO-02"));
    set_state(&project, "TASK-01", "closes_after", "[]");
    assert_board(&project, ["in_progress", "planned"], Some("STO-01"));
}

#[test]
fn rf13_story_held_by_another_does_not_hold_the_turn() {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    set_statuses(&project, &["TASK-01", "TASK-02", "TASK-06"], "done");
    set_state(&project, "TASK-05", "depends_on", "[TASK-03]");
    assert_eq!(json(&project)["da_vez"], Value::Null);
    decide(&project, "STO-01", "accepted");
    assert_eq!(json(&project)["da_vez"], "STO-02");
    set_state(&project, "TASK-06", "status", "approved");
    set_state(&project, "TASK-06", "depends_on", "[TASK-05]");
    assert_eq!(json(&project)["da_vez"], "STO-02");
}

#[test]
fn rf13_story_held_by_another_behind_a_closing_task() {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    set_statuses(&project, &["TASK-05"], "executed");
    set_state(&project, "TASK-05", "closes_after", "[TASK-03]");
    set_state(&project, "TASK-06", "depends_on", "[TASK-05]");
    assert_eq!(json(&project)["da_vez"], Value::Null);
    decide(&project, "STO-01", "accepted");
    assert_eq!(json(&project)["da_vez"], "STO-02");
}

#[test]
fn cb09_cancelled_story_releases_the_dependents() {
    let project = dependent();
    set_statuses(&project, &["TASK-01", "TASK-02"], "cancelled");
    assert_board(&project, ["cancelled", "planned"], Some("STO-02"));
}

#[test]
fn cb10_cancelling_the_last_open_task_makes_it_ready() {
    let project = created_with_stories();
    set_state(&project, "TASK-01", "status", "done");
    set_state(&project, "TASK-02", "status", "cancelled");
    assert_board(&project, ["ready", "planned"], Some("STO-02"));
}

#[test]
fn rf11_messages_of_list() {
    let text = list(&created_without_stories());
    let expected = "SPEC-001 não tem histórias.\nPróximo: nada a fazer: consulta concluída\n";
    assert_eq!(text, expected);

    let project = created_with_stories();
    let (ok, _, stderr) = run(&project, &["story", "list", "SPEC-009"]);
    assert!(!ok);
    assert!(stderr.contains("spec SPEC-009 não encontrada"), "{stderr}");

    let content = story_file(&project, "STO-01");
    let (before, rest) = content.split_once("criteria:\n").unwrap();
    let decisions = rest.find("decisions:").unwrap();
    write_story(
        &project,
        "STO-01",
        &format!("{before}{}", &rest[decisions..]),
    );
    let (ok, _, stderr) = run(&project, &LIST);
    assert!(!ok);
    assert!(stderr.contains("arquivo de história ilegível:"), "{stderr}");
    assert!(stderr.contains("(falta \"criteria\")"), "{stderr}");
}
