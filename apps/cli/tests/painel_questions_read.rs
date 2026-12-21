//! Leitura das perguntas pela API do painel: `GET /api/perguntas/<ESCOPO>` (SPEC-105, RF-15, RF-18, CB-08, CB-09, CT-14).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use std::fs;

use common::painel_http::{body_text, get_raw, start, Running};
use common::questions::{
    panel_document, project_with_specs, question_block, questions_file, round_of, spec_project,
    with_specs, write_round, ROUND_TWO,
};
use common::Project;
use serde_json::{json, Value};
use vostok::support::sha256_hex;

fn answer_in_chat(project: &Project, scope: &str, id: &str, extra: &[&str]) {
    project
        .vostok()
        .args(["question", "answer", scope, id])
        .args(extra)
        .assert()
        .success();
}

fn file_hash(project: &Project, scope: &str) -> String {
    sha256_hex(&fs::read(questions_file(project, scope)).unwrap())
}

fn assert_refused(painel: &Running, scope: &str, status: &str, message: &str) {
    let response = get_raw(painel.address, &format!("/api/perguntas/{scope}"), None);
    let text = body_text(&response);
    assert!(
        response.status().contains(status),
        "{scope}: {} {text}",
        response.head
    );
    assert!(
        text.contains(message),
        "{scope}: faltou {message:?} em {text}"
    );
}

#[test]
fn get_brings_questions_states_current_answer_origin_and_sha256() {
    let project = spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    answer_in_chat(&project, "SPEC-001", "Q-01", &["--opcao", "A"]);
    answer_in_chat(
        &project,
        "SPEC-001",
        "Q-01",
        &["--opcao", "B", "--comentario", "prefiro"],
    );
    let painel = start(project.root());
    let document = panel_document(painel.address, "SPEC-001");
    let hash = file_hash(&project, "SPEC-001");
    assert_eq!(document["escopo"], "SPEC-001");
    assert_eq!(document["arquivo"], "work/perguntas/SPEC-001.yml");
    assert_eq!(document["decisoes"], "work/decisoes/SPEC-001.md");
    assert_eq!(document["sha256"], hash);
    assert_eq!(document["total"], 2);
    assert_eq!(document["pendentes"], 1);
    assert_eq!(document["proxima"], "Q-02");

    let first = &document["perguntas"][0];
    assert_eq!(first["id"], "Q-01");
    assert_eq!(first["escopo"], "SPEC-001");
    assert_eq!(first["sha256"], hash);
    assert_eq!(first["rodada"], 1);
    assert_eq!(first["estado"], "respondida");
    assert_eq!(first["motivo"], "");
    assert_eq!(first["titulo"], "Onde o formulário grava as respostas?");
    assert_eq!(first["vigente"]["opcao"], "B");
    assert_eq!(first["vigente"]["comentario"], "prefiro");
    assert_eq!(first["vigente"]["origem"], "chat");
    let history = first["historico"].as_array().unwrap();
    assert_eq!(history.len(), 1, "{first}");
    assert_eq!(history[0]["opcao"], "A");

    let second = &document["perguntas"][1];
    assert_eq!(second["id"], "Q-02");
    assert_eq!(second["sha256"], hash);
    assert_eq!(second["estado"], "pendente");
    assert_eq!(second.get("vigente"), Some(&Value::Null));
    assert_eq!(second["historico"], json!([]));
}

#[test]
fn get_brings_the_optional_fields_only_when_filled_and_the_reason() {
    let project = spec_project();
    let full = question_block("Completa", "")
        + "    hoje: \"Só no chat.\"\n    spec_preve: \"Um arquivo.\"\n    sugerido_em: \"estudo, decisão 8\"\n    codigo: { antes: \"a: 1\", depois: \"a: 2\", linguagem: \"yaml\" }\n    exemplo: \"Um exemplo.\"\n";
    let dependent = question_block("Dependente", "{ pergunta: Q-01, opcao: B }");
    write_round(&project, "SPEC-001", &round_of(1, &[full, dependent])).success();
    let painel = start(project.root());

    let document = panel_document(painel.address, "SPEC-001");
    let first = &document["perguntas"][0];
    assert_eq!(first["hoje"], "Só no chat.");
    assert_eq!(first["spec_preve"], "Um arquivo.");
    assert_eq!(first["sugerido_em"], "estudo, decisão 8");
    assert_eq!(first["exemplo"], "Um exemplo.");
    assert_eq!(
        first["codigo"],
        json!({ "antes": "a: 1", "depois": "a: 2", "linguagem": "yaml" })
    );
    assert_eq!(first.get("depende"), None);
    let second = &document["perguntas"][1];
    assert_eq!(second["titulo"], "Dependente");
    for key in ["hoje", "spec_preve", "sugerido_em", "codigo", "exemplo"] {
        assert_eq!(second.get(key), None, "{key}");
    }
    assert_eq!(
        second["depende"],
        json!({ "pergunta": "Q-01", "opcao": "B" })
    );
    assert_eq!(second["estado"], "bloqueada");
    assert_eq!(second["motivo"], "espera a resposta da Q-01");

    answer_in_chat(&project, "SPEC-001", "Q-01", &["--opcao", "A"]);
    let document = panel_document(painel.address, "SPEC-001");
    assert_eq!(document["perguntas"][1]["estado"], "nao_se_aplica");
    assert_eq!(document["pendentes"], 0);
    assert_eq!(document.get("proxima"), Some(&Value::Null));
}

#[test]
fn get_brings_inherited_questions_with_the_project_sha256() {
    let project = project_with_specs();
    let own = round_of(1, &[question_block("Própria", "")]);
    write_round(&project, "SPEC-001", &own).success();
    let shared = with_specs(question_block("Do projeto", ""), "SPEC-001");
    write_round(&project, "PRJ-001", &round_of(1, &[shared])).success();
    let painel = start(project.root());

    let document = panel_document(painel.address, "SPEC-001");
    let inherited = &document["herdadas"][0];
    assert_eq!(inherited["id"], "PRJ-001/Q-01");
    assert_eq!(inherited["escopo"], "PRJ-001");
    assert_eq!(inherited["titulo"], "Do projeto");
    assert_eq!(inherited["specs"], json!(["SPEC-001"]));
    assert_eq!(inherited["sha256"], file_hash(&project, "PRJ-001"));
    assert_ne!(inherited["sha256"], document["sha256"]);
    assert_eq!(document["sha256"], file_hash(&project, "SPEC-001"));
    assert_eq!(document["total"], 1);

    for scope in ["SPEC-002", "PRJ-001"] {
        let document = panel_document(painel.address, scope);
        assert_eq!(document["herdadas"], json!([]), "{scope}");
    }
}

#[test]
fn get_without_a_file_is_empty_and_an_unknown_scope_is_404() {
    let project = spec_project();
    let painel = start(project.root());
    let document = panel_document(painel.address, "SPEC-001");
    assert_eq!(document["sha256"], "");
    assert_eq!(document["perguntas"], json!([]));
    assert_eq!(document["herdadas"], json!([]));
    assert_eq!(document["arquivo"], "work/perguntas/SPEC-001.yml");
    assert_eq!(document["decisoes"], "work/decisoes/SPEC-001.md");

    assert_refused(&painel, "SPEC-099", " 404 ", "spec SPEC-099 não encontrada");
    for scope in ["spec-001", "SPEC-001/Q-01", "..%2FSPEC-001"] {
        assert_refused(&painel, scope, " 404 ", "nao encontrado");
    }
}

#[test]
fn get_of_an_unreadable_file_is_500() {
    for broken in ["SPEC-001", "PRJ-001"] {
        let project = project_with_specs();
        let path = questions_file(&project, broken);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "sem dois pontos\n").unwrap();
        let painel = start(project.root());
        assert_refused(&painel, "SPEC-001", " 500 ", "esperado \"chave: valor\"");
    }
}
