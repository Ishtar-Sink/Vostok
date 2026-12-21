//! Retomada entre o chat e o painel (SPEC-105, RF-28, CB-03, CT-24).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use common::painel_http::{body_text, page_token, post, start, trusted};
use common::questions::{
    many_questions, panel_document, spec_project, states_project, write_round,
};
use serde_json::{json, Value};

fn list_json(project: &common::Project, scope: &str) -> Value {
    let output = project
        .vostok()
        .args(["question", "list", scope, "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn resume_between_chat_and_panel_follows_the_next_unanswered_question() {
    let project = spec_project();
    write_round(&project, "SPEC-001", &many_questions(3)).success();
    project
        .vostok()
        .args(["question", "answer", "SPEC-001", "Q-01", "--opcao", "B"])
        .assert()
        .success();
    let painel = start(project.root());
    let document = panel_document(painel.address, "SPEC-001");
    assert_eq!(document["perguntas"][0]["estado"], "respondida");
    assert_eq!(document["perguntas"][0]["vigente"]["opcao"], "B");
    assert_eq!(document["perguntas"][0]["vigente"]["origem"], "chat");

    let token = page_token(painel.address);
    let headers = trusted(painel.address, "127.0.0.1", &token);
    let body = json!({"recomendada": true, "sha256": document["sha256"]}).to_string();
    let response = post(
        painel.address,
        "/api/perguntas/SPEC-001/Q-02/responder",
        &headers,
        &body,
    );
    assert!(
        response.status().contains(" 200 "),
        "{} {}",
        response.head,
        body_text(&response)
    );

    let listed = list_json(&project, "SPEC-001");
    assert_eq!(listed["proxima"], "Q-03");
    assert_eq!(listed["perguntas"][1]["estado"], "respondida");
    let text = project
        .vostok()
        .args(["question", "list", "SPEC-001"])
        .output()
        .unwrap();
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.starts_with("SPEC-001: 3 perguntas, 1 pendentes (próxima: Q-03)"),
        "{text}"
    );

    project
        .vostok()
        .args(["question", "answer", "SPEC-001", "Q-03", "--recomendada"])
        .assert()
        .success();
    let document = panel_document(painel.address, "SPEC-001");
    assert_eq!(document["proxima"], Value::Null);
}

#[test]
fn the_next_unanswered_question_skips_a_review_question() {
    let project = states_project();
    let listed = list_json(&project, "SPEC-001");
    assert_eq!(listed["proxima"], "Q-04");
    assert_eq!(listed["perguntas"][1]["estado"], "rever");
}
