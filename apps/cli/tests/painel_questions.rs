//! Resposta às perguntas pela API do painel: `POST /api/perguntas/<ESCOPO>/<ID>/responder` (SPEC-105, RF-15, RF-19, RF-20, RNF-06, CB-03, CB-09, CT-15, CT-16, CT-17).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use std::fs;

use common::painel_http::{body_text, page_token, post, send, start, trusted, Raw, Running};
use common::questions::{
    decisions_file, panel_document, project_with_specs, question_block, questions_file, round_of,
    spec_project, with_specs, write_round, ROUND_TWO,
};
use common::Project;
use serde_json::{json, Value};

const NOTHING_WRITTEN: &str = "nada foi gravado";
/// Corpo no formato certo, para as recusas que vêm antes ou depois da conferência do hash.
const VALID_BODY: &str = r#"{"opcao": "A", "sha256": "0"}"#;

/// Um pedido que o painel recusa: a rota, o corpo, o código e o trecho da mensagem.
struct Case<'a> {
    route: &'a str,
    body: &'a str,
    status: u16,
    message: &'a str,
}

fn case<'a>(route: &'a str, body: &'a str, status: u16, message: &'a str) -> Case<'a> {
    Case {
        route,
        body,
        status,
        message,
    }
}

fn route_of(target: &str) -> String {
    format!("/api/perguntas/{target}/responder")
}

fn answer(painel: &Running, route: &str, body: &str) -> Raw {
    let token = page_token(painel.address);
    let headers = trusted(painel.address, "127.0.0.1", &token);
    post(painel.address, &route_of(route), &headers, body)
}

/// Envia a resposta exigindo 200; devolve o documento.
fn accepted(painel: &Running, route: &str, body: &Value) -> Value {
    let response = answer(painel, route, &body.to_string());
    let text = body_text(&response);
    assert!(
        response.status().contains(" 200 "),
        "{} {text}",
        response.head
    );
    serde_json::from_str(&text).unwrap()
}

/// O nome e os bytes de todos os arquivos de perguntas e de decisões, em ordem.
fn snapshot(project: &Project) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for folder in ["work/perguntas", "work/decisoes"] {
        let Ok(entries) = fs::read_dir(project.harness().join(folder)) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            files.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
    files.sort();
    files
}

/// Exige o código, o trecho e nenhum arquivo mudado; devolve o texto da resposta.
fn refused(project: &Project, painel: &Running, case: &Case) -> String {
    let before = snapshot(project);
    let response = answer(painel, case.route, case.body);
    let text = body_text(&response);
    let (route, body) = (case.route, case.body);
    assert!(
        response.status().contains(&format!(" {} ", case.status)),
        "{route} {body}: {} {text}",
        response.head
    );
    assert!(
        text.contains(case.message),
        "{route} {body}: faltou {:?} em {text}",
        case.message
    );
    assert!(before == snapshot(project), "{route} {body} gravou algo");
    text
}

fn chat(project: &Project, scope: &str, id: &str, extra: &[&str]) {
    project
        .vostok()
        .args(["question", "answer", scope, id])
        .args(extra)
        .assert()
        .success();
}

fn hash_of(painel: &Running, scope: &str) -> String {
    let document = panel_document(painel.address, scope);
    document["sha256"].as_str().unwrap().to_string()
}

fn questions(project: &Project, scope: &str) -> String {
    fs::read_to_string(questions_file(project, scope)).unwrap()
}

fn assert_panel_answered_b(project: &Project, scope: &str) {
    let file = questions(project, scope);
    assert!(
        file.contains("origem: \"painel\"") && file.contains("opcao: \"B\""),
        "{file}"
    );
}

fn decisions(project: &Project, scope: &str) -> String {
    fs::read_to_string(decisions_file(project, scope)).unwrap()
}

fn project_with_round() -> Project {
    let project = spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    project
}

/// O projeto da rodada com o painel aberto e o hash lido.
fn open_round() -> (Project, Running, String) {
    let project = project_with_round();
    let painel = start(project.root());
    let hash = hash_of(&painel, "SPEC-001");
    (project, painel, hash)
}

/// O PRJ-001 com uma pergunta que vale para as specs listadas.
fn project_with_shared(specs: &str) -> Project {
    let project = project_with_specs();
    let shared = with_specs(question_block("Do projeto", ""), specs);
    write_round(&project, "PRJ-001", &round_of(1, &[shared])).success();
    project
}

#[test]
fn post_records_the_answer_with_origin_painel_and_in_the_decisions() {
    let (project, painel, hash) = open_round();
    let document = accepted(
        &painel,
        "SPEC-001/Q-01",
        &json!({ "opcao": "B", "comentario": "prefiro", "sha256": hash }),
    );
    assert_panel_answered_b(&project, "SPEC-001");
    let line = "Onde o formulário grava as respostas? → B: Navegador (comentário: prefiro)";
    let recorded = decisions(&project, "SPEC-001");
    assert!(recorded.contains(line), "{recorded}");
    assert_eq!(document, panel_document(painel.address, "SPEC-001"));
    assert_eq!(document["perguntas"][0]["estado"], "respondida");
    assert_eq!(document["proxima"], "Q-02");

    let document = accepted(
        &painel,
        "SPEC-001/Q-02",
        &json!({ "recomendada": true, "sha256": document["perguntas"][1]["sha256"] }),
    );
    assert_eq!(document["perguntas"][1]["vigente"]["opcao"], "B");
    assert_eq!(document.get("proxima"), Some(&Value::Null));
}

#[test]
fn post_writes_the_same_as_the_chat_command() {
    let by_chat = project_with_round();
    chat(&by_chat, "SPEC-001", "Q-01", &["--outro", "Em memória"]);
    let by_panel = project_with_round();
    let painel = start(by_panel.root());
    let hash = hash_of(&painel, "SPEC-001");
    accepted(
        &painel,
        "SPEC-001/Q-01",
        &json!({ "outro": "Em memória", "sha256": hash }),
    );
    let without_dates = |project: &Project| -> String {
        questions(project, "SPEC-001")
            .lines()
            .filter(|line| !line.trim_start().starts_with("data:"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let from_panel = without_dates(&by_panel);
    assert!(from_panel.contains("origem: \"painel\""), "{from_panel}");
    assert_eq!(
        from_panel.replace("origem: \"painel\"", "origem: \"chat\""),
        without_dates(&by_chat)
    );
    let row = |project: &Project| -> String {
        let text = decisions(project, "SPEC-001");
        text[text.find("| resposta |").unwrap()..].to_string()
    };
    assert_eq!(row(&by_panel), row(&by_chat));
}

#[test]
fn post_on_an_inherited_question_records_in_the_project() {
    let project = project_with_shared("SPEC-001, SPEC-002");
    let painel = start(project.root());
    let before = panel_document(painel.address, "SPEC-001");
    let body = json!({ "opcao": "B", "sha256": before["herdadas"][0]["sha256"] });
    let document = accepted(&painel, "SPEC-001/PRJ-001/Q-01", &body);
    assert_eq!(document["escopo"], "SPEC-001");
    assert_eq!(document["herdadas"][0]["estado"], "respondida");
    assert_panel_answered_b(&project, "PRJ-001");
    assert!(!questions_file(&project, "SPEC-001").exists());
    for scope in ["PRJ-001", "SPEC-001", "SPEC-002"] {
        let recorded = decisions(&project, scope);
        assert!(
            recorded.contains("Do projeto → B: B"),
            "{scope}: {recorded}"
        );
    }
    let message = "as perguntas de PRJ-001 mudaram depois de abertas";
    let body = body.to_string();
    let expected = case("SPEC-001/PRJ-001/Q-01", &body, 409, message);
    refused(&project, &painel, &expected);
}

#[test]
fn post_with_an_old_sha256_is_409_and_writes_nothing() {
    let (project, painel, old) = open_round();
    chat(&project, "SPEC-001", "Q-02", &["--opcao", "A"]);
    let message =
        "as perguntas de SPEC-001 mudaram depois de abertas; recarregue; nada foi gravado";
    for option in ["B", "Z"] {
        let body = json!({ "opcao": option, "sha256": old }).to_string();
        let expected = case("SPEC-001/Q-01", &body, 409, message);
        refused(&project, &painel, &expected);
    }
}

#[test]
fn post_without_sha256_or_with_an_invalid_body_is_400() {
    let (project, painel, hash) = open_round();
    let with_hash = |fields: &str| format!("{{{fields}\"sha256\": \"{hash}\"}}");
    let missing = r#"{"opcao": "A"}"#.to_string();
    let bodies = [
        r#"{"opcao": "A", "sha256": null}"#.to_string(),
        String::new(),
        "[]".to_string(),
        "não é json".to_string(),
        with_hash(""),
        with_hash(r#""opcao": "A", "outro": "x", "#),
        with_hash(r#""opcao": "A", "recomendada": true, "#),
        with_hash(r#""recomendada": false, "#),
        with_hash(r#""recomendada": "sim", "#),
        with_hash(r#""opcao": 1, "#),
        with_hash(r#""opcao": "A", "comentario": null, "#),
    ];
    let send_body = |body: &str| {
        let expected = case("SPEC-001/Q-01", body, 400, NOTHING_WRITTEN);
        refused(&project, &painel, &expected)
    };
    let text = send_body(&missing);
    assert!(text.contains("sha256"), "{text}");
    for body in &bodies {
        send_body(body);
    }
}

#[test]
fn post_with_an_unknown_option_or_empty_outro_is_400() {
    let (project, painel, hash) = open_round();
    let refuse = |body: Value, message: &str| {
        let body = body.to_string();
        let expected = case("SPEC-001/Q-01", &body, 400, message);
        let text = refused(&project, &painel, &expected);
        assert!(text.ends_with(NOTHING_WRITTEN), "{text}");
    };
    let unknown = json!({ "opcao": "Z", "sha256": hash });
    refuse(unknown, "a opção Z não existe na Q-01");
    let empty = json!({ "outro": "   ", "sha256": hash });
    refuse(empty, "a resposta Outro pede um texto");
}

#[test]
fn post_on_a_blocked_or_not_applicable_question_is_400() {
    let project = spec_project();
    let blocks = [
        question_block("Origem", ""),
        question_block("Dependente", "{ pergunta: Q-01, opcao: B }"),
    ];
    write_round(&project, "SPEC-001", &round_of(1, &blocks)).success();
    let painel = start(project.root());
    let refuse = |message: &str| {
        let body = json!({ "opcao": "A", "sha256": hash_of(&painel, "SPEC-001") }).to_string();
        let expected = case("SPEC-001/Q-02", &body, 400, message);
        refused(&project, &painel, &expected);
    };
    refuse("a Q-02 está bloqueada");
    chat(&project, "SPEC-001", "Q-01", &["--opcao", "A"]);
    refuse("a Q-02 está não se aplica");
}

#[test]
fn post_on_an_unknown_scope_or_question_is_404() {
    let project = project_with_shared("SPEC-001");
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    let painel = start(project.root());
    let refuse = |route: &str, message: &str| {
        let expected = case(route, VALID_BODY, 404, message);
        refused(&project, &painel, &expected)
    };
    for route in ["SPEC-001/q-1", "SPEC-001/SPEC-002/Q-01"] {
        refuse(route, "nao encontrado");
    }
    for (route, message) in [
        ("SPEC-099/Q-01", "spec SPEC-099 não encontrada"),
        ("SPEC-001/Q-99", "a pergunta Q-99 não existe em SPEC-001"),
        ("SPEC-001/PRJ-009/Q-01", "o projeto PRJ-009 não existe"),
        ("SPEC-002/PRJ-001/Q-01", "não vale para a SPEC-002"),
    ] {
        let text = refuse(route, message);
        assert!(text.ends_with(NOTHING_WRITTEN), "{route}: {text}");
    }
}

#[test]
fn post_without_token_or_from_another_origin_is_403_and_a_large_body_is_400() {
    let (project, painel, hash) = open_round();
    let body = json!({ "opcao": "A", "sha256": hash }).to_string();
    let good = trusted(painel.address, "127.0.0.1", &page_token(painel.address));
    let without = |name: &str| {
        let mut headers = good.clone();
        headers.retain(|(key, _)| key != name);
        headers
    };
    let changed = |name: &str, value: &str| {
        let mut headers = without(name);
        headers.push((name.to_string(), value.to_string()));
        headers
    };
    let evil_host = format!("evil.example:{}", painel.address.port());
    let before = snapshot(&project);
    for headers in [
        without("X-Vostok-Token"),
        changed("X-Vostok-Token", &"0".repeat(64)),
        changed("Origin", "http://evil.example"),
        without("Origin"),
        changed("Host", &evil_host),
    ] {
        let head = post(painel.address, &route_of("SPEC-001/Q-01"), &headers, &body).head;
        assert!(head.contains(" 403 "), "{headers:?} {head}");
        assert!(before == snapshot(&project), "{headers:?} gravou algo");
    }
    let large =
        json!({ "opcao": "A", "comentario": "a".repeat(17_000), "sha256": hash }).to_string();
    let expected = case("SPEC-001/Q-01", &large, 400, "corpo grande demais");
    refused(&project, &painel, &expected);
}

#[test]
fn only_the_answer_route_accepts_post() {
    let project = project_with_round();
    let painel = start(project.root());
    let before = snapshot(&project);
    for (method, target, status) in [
        ("POST", "SPEC-001/Q-01/responder", " 403 "),
        ("POST", "SPEC-001", " 405 "),
        ("POST", "SPEC-001/Q-01", " 405 "),
        ("POST", "SPEC-001/Q-01/apagar", " 405 "),
        ("POST", "SPEC-001/A/B/Q-01/responder", " 405 "),
        ("PUT", "SPEC-001/Q-01/responder", " 405 "),
    ] {
        let path = format!("/api/perguntas/{target}");
        let head = send(painel.address, method, &path, &[], VALID_BODY).head;
        assert!(head.contains(status), "{method} {target}: {head}");
    }
    assert!(before == snapshot(&project), "um dos pedidos gravou algo");
}

#[test]
fn post_on_an_unreadable_file_is_500() {
    for (broken, route) in [
        ("SPEC-001", "SPEC-001/Q-01"),
        ("PRJ-001", "SPEC-001/PRJ-001/Q-01"),
    ] {
        let project = project_with_specs();
        let path = questions_file(&project, broken);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "sem dois pontos\n").unwrap();
        let painel = start(project.root());
        let expected = case(route, VALID_BODY, 500, "esperado \"chave: valor\"");
        let text = refused(&project, &painel, &expected);
        assert!(!text.contains(NOTHING_WRITTEN), "{text}");
    }
}
