//! A API do painel traz a pausa do projeto em /api/projetos e em /api/projetos/<PRJ_ID> (SPEC-127, CT-12, CB-07).

#![cfg(feature = "painel")]

mod aval;
mod common;

use std::fs;
use std::net::SocketAddr;

use aval::{new_project, project_dir, set_project_line};
use common::painel_http::{body_text, get_raw, start};
use common::Project;
use serde_json::Value;

const REASON: &str = "prioridade mudou";

fn api(address: SocketAddr, target: &str) -> Value {
    let response = get_raw(address, target, None);
    let text = body_text(&response);
    assert!(
        response.status().contains(" 200 "),
        "{} {text}",
        response.head
    );
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn approved_project() -> Project {
    let project = Project::new();
    new_project(&project, "Loja");
    set_project_line(&project, "PRJ-001", "status:", "status: approved");
    project
}

fn pause(project: &Project) {
    let output = project
        .vostok()
        .args(["project", "pause", "PRJ-001", "--motivo", REASON])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

fn paused_at(project: &Project) -> String {
    let state = fs::read_to_string(project_dir(project, "PRJ-001").join("estado.yml")).unwrap();
    state
        .lines()
        .find_map(|line| line.strip_prefix("paused_at: "))
        .unwrap()
        .to_string()
}

fn assert_pause(address: SocketAddr, at: &str, reason: &str) {
    let list = api(address, "/api/projetos");
    let detail = api(address, "/api/projetos/PRJ-001");
    assert_eq!(list["projects"][0]["paused_at"], at);
    assert_eq!(list["projects"][0]["paused_reason"], reason);
    assert_eq!(detail["meta"]["paused_at"], at);
    assert_eq!(detail["meta"]["paused_reason"], reason);
}

#[test]
fn list_and_detail_carry_the_pause_fields() {
    let project = approved_project();
    pause(&project);
    let at = paused_at(&project);
    let running = start(project.root());

    assert_pause(running.address, &at, REASON);
    let list = api(running.address, "/api/projetos");
    assert_eq!(list["projects"][0]["status"], "approved");
}

#[test]
fn project_without_pause_has_empty_pause_fields() {
    let project = approved_project();
    let running = start(project.root());

    assert_pause(running.address, "", "");
}

#[test]
fn resumed_project_goes_back_to_empty_pause_fields() {
    let project = approved_project();
    pause(&project);
    let output = project
        .vostok()
        .args(["project", "resume", "PRJ-001"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let running = start(project.root());

    assert_pause(running.address, "", "");
}

#[test]
fn closed_project_keeps_the_pause_fields_in_the_api() {
    let project = approved_project();
    pause(&project);
    let at = paused_at(&project);
    set_project_line(&project, "PRJ-001", "status:", "status: closed");
    let running = start(project.root());

    assert_pause(running.address, &at, REASON);
    let detail = api(running.address, "/api/projetos/PRJ-001");
    assert_eq!(detail["meta"]["status"], "closed");
}
