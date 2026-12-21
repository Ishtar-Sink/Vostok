//! Índice dos escopos com perguntas em aberto: `GET /api/perguntas` (SPEC-105, RF-29, CT-25).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use std::fs;
use std::net::SocketAddr;

use common::painel_http::{body_text, get_raw, start};
use common::questions::{
    answer_states, panel_document, project_with_specs, question_block, questions_file, round_of,
    states_project, states_round, with_specs, write_round, ROUND_TWO,
};
use serde_json::{json, Value};

fn panel_index(address: SocketAddr) -> Value {
    let response = get_raw(address, "/api/perguntas", None);
    let text = body_text(&response);
    assert!(
        response.status().contains(" 200 "),
        "{} {text}",
        response.head
    );
    assert_eq!(
        response.header("Content-Type").as_deref(),
        Some("application/json; charset=utf-8")
    );
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn open_in_document(document: &Value) -> u64 {
    document["perguntas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|question| matches!(question["estado"].as_str(), Some("pendente" | "rever")))
        .count() as u64
}

fn open_in_index(index: &Value, scope: &str) -> u64 {
    index["escopos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["escopo"] == scope)
        .map_or(0, |entry| entry["abertas"].as_u64().unwrap())
}

#[test]
fn index_counts_pending_and_review_and_skips_blocked_answered_and_not_applicable() {
    let project = states_project();
    let painel = start(project.root());
    let document = panel_document(painel.address, "SPEC-001");
    let states: Vec<&str> = document["perguntas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|question| question["estado"].as_str().unwrap())
        .collect();
    assert_eq!(
        states,
        [
            "respondida",
            "rever",
            "bloqueada",
            "pendente",
            "nao_se_aplica",
            "respondida"
        ]
    );
    assert_eq!(
        panel_index(painel.address),
        json!({"escopos": [{"escopo": "SPEC-001", "titulo": "Teste", "abertas": 2}]})
    );
}

#[test]
fn index_count_equals_the_open_questions_of_each_scope_document() {
    let project = project_with_specs();
    write_round(&project, "SPEC-001", &states_round()).success();
    answer_states(&project);
    write_round(&project, "SPEC-002", ROUND_TWO).success();
    let inherited = with_specs(question_block("Do projeto", ""), "SPEC-001, SPEC-002");
    write_round(&project, "PRJ-001", &round_of(1, &[inherited])).success();
    let painel = start(project.root());
    let index = panel_index(painel.address);
    for scope in ["SPEC-001", "SPEC-002", "PRJ-001"] {
        let document = panel_document(painel.address, scope);
        assert_eq!(
            open_in_index(&index, scope),
            open_in_document(&document),
            "{scope}: {index}"
        );
    }
    assert_eq!(open_in_index(&index, "SPEC-001"), 2);
}

#[test]
fn index_counts_an_inherited_question_only_in_its_project() {
    let project = project_with_specs();
    let inherited = with_specs(question_block("Do projeto", ""), "SPEC-001, SPEC-002");
    write_round(&project, "PRJ-001", &round_of(1, &[inherited])).success();
    let painel = start(project.root());
    assert_eq!(
        panel_index(painel.address),
        json!({"escopos": [{"escopo": "PRJ-001", "titulo": "Loja", "abertas": 1}]})
    );
    for scope in ["SPEC-001", "SPEC-002"] {
        let document = panel_document(painel.address, scope);
        assert_eq!(document["herdadas"][0]["estado"], "pendente", "{scope}");
    }
}

#[test]
fn index_skips_scopes_without_open_questions_missing_specs_and_archived_ones() {
    let project = project_with_specs();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    write_round(&project, "SPEC-002", ROUND_TWO).success();
    write_round(
        &project,
        "PRJ-001",
        &round_of(1, &[question_block("Fechada", "")]),
    )
    .success();
    project
        .vostok()
        .args(["question", "answer", "PRJ-001", "Q-01", "--recomendada"])
        .assert()
        .success();
    fs::copy(
        questions_file(&project, "SPEC-001"),
        questions_file(&project, "SPEC-009"),
    )
    .unwrap();
    let archived = project.harness().join("work/.archive/SPEC-002");
    fs::create_dir_all(&archived).unwrap();
    let draft = project
        .harness()
        .join("work/specs/draft/SPEC-002-segunda.md");
    fs::rename(draft, archived.join("spec.md")).unwrap();
    let painel = start(project.root());
    assert_eq!(
        panel_index(painel.address),
        json!({"escopos": [{"escopo": "SPEC-001", "titulo": "Primeira", "abertas": 2}]})
    );
}

#[test]
fn index_of_a_project_without_the_questions_folder_is_empty_and_a_broken_file_hides_only_its_scope()
{
    let project = project_with_specs();
    let painel = start(project.root());
    assert_eq!(panel_index(painel.address), json!({"escopos": []}));
    write_round(&project, "SPEC-002", ROUND_TWO).success();
    fs::write(questions_file(&project, "SPEC-001"), "sem dois pontos").unwrap();
    assert_eq!(
        panel_index(painel.address),
        json!({"escopos": [{"escopo": "SPEC-002", "titulo": "Segunda", "abertas": 2}]})
    );
}
