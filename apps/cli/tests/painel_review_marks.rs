//! Marcas por item do Deve: no POST de conferência do painel (SPEC-105, RF-37, RF-38, RF-39, CB-07, CT-32).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use common::painel_http::*;
use common::Project;

const RULES: &str = "  - Deve:\n    1. A saída traz o valor.\n    2. O código de saída é 0.\n    3. Nada mais aparece.\n";

fn rich_project() -> Project {
    writable_project_with(&format!("{DEFAULT_VERIFICATION}{RULES}"))
}

fn send_review(painel: &Running, action: &str, body: &str) -> Raw {
    let token = page_token(painel.address);
    post(
        painel.address,
        &format!("{REVIEW_ROUTE}/{action}"),
        &trusted(painel.address, "127.0.0.1", &token),
        body,
    )
}

/// Envia a conferência exigindo 200; devolve o corpo.
fn accepted(painel: &Running, action: &str, body: &str) -> String {
    let response = send_review(painel, action, body);
    let text = body_text(&response);
    assert!(
        response.status().contains(" 200 "),
        "{} {text}",
        response.head
    );
    text
}

fn snapshot(project: &Project) -> [String; 2] {
    ["conferencias.md", "registro.md"].map(|name| task_file(project, name))
}

fn refused(project: &Project, painel: &Running, action: &str, body: &str, message: &str) {
    let before = snapshot(project);
    let response = send_review(painel, action, body);
    let text = body_text(&response);
    assert!(
        response.status().contains(" 400 "),
        "{body}: {} {text}",
        response.head
    );
    assert!(
        text.contains(message),
        "{body}: faltou {message:?} em {text}"
    );
    assert_eq!(before, snapshot(project), "{body} gravou algo");
}

fn row(project: &Project) -> String {
    task_file(project, "conferencias.md")
        .lines()
        .find(|line| line.starts_with("| EV-01 |"))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn accept_records_the_marks_column() {
    let project = rich_project();
    let painel = start(project.root());
    accepted(
        &painel,
        "aceitar",
        r#"{"texto": "bate", "marcas": {"1": "ok", "2": "ok", "3": "ok"}}"#,
    );
    let line = row(&project);
    assert!(
        line.ends_with("| painel | bate | 1:ok 2:ok 3:ok |"),
        "{line}"
    );
}

#[test]
fn reject_starts_the_reason_with_the_failed_item() {
    let project = rich_project();
    let painel = start(project.root());
    let body = accepted(
        &painel,
        "recusar",
        r#"{"texto": "saiu 1", "marcas": {"1": "ok", "2": "falhou"}}"#,
    );
    assert!(
        body.contains(r#""reason":"Item 2 falhou: saiu 1""#),
        "{body}"
    );
    let line = row(&project);
    assert!(
        line.ends_with("| painel | Item 2 falhou: saiu 1 | 1:ok 2:falhou |"),
        "{line}"
    );
}

#[test]
fn accept_with_a_failure_or_a_missing_mark_is_400() {
    let project = rich_project();
    let painel = start(project.root());
    let cases = [
        ("{}", "sem marca: 1, 2, 3"),
        (r#"{"marcas": {}}"#, "sem marca: 1, 2, 3"),
        (r#"{"marcas": {"1": "ok"}}"#, "sem marca: 2, 3"),
        (
            r#"{"marcas": {"1": "ok", "2": "ok", "3": "falhou"}}"#,
            "com falha nos itens: 3",
        ),
    ];
    for (body, message) in cases {
        refused(&project, &painel, "aceitar", body, message);
    }
}

#[test]
fn invalid_marks_are_400_without_recording() {
    let project = rich_project();
    let painel = start(project.root());
    let cases = [
        (r#"{"marcas": {"9": "ok"}}"#, "não tem o item 9 no 'Deve:'"),
        (
            r#"{"marcas": {"1": "talvez"}}"#,
            "marca inválida no item 1: 'talvez'",
        ),
        (
            r#"{"marcas": {"x": "ok"}}"#,
            "item inválido nas marcas: 'x'",
        ),
        (r#"{"marcas": {"1": 1}}"#, "marca inválida no item 1: '1'"),
        (r#"{"marcas": []}"#, "'marcas' fora do formato"),
        (r#"{"marcas": null}"#, "'marcas' fora do formato"),
    ];
    for (body, message) in cases {
        refused(&project, &painel, "aceitar", body, message);
    }
    refused(
        &project,
        &painel,
        "retirar",
        r#"{"texto": "engano", "marcas": {"1": "ok"}}"#,
        "a retirada não aceita marcas",
    );
}

#[test]
fn evidence_without_deve_is_accepted_without_marks() {
    let project = writable_project();
    let painel = start(project.root());
    refused(
        &project,
        &painel,
        "aceitar",
        r#"{"marcas": {"1": "ok"}}"#,
        "não tem 'Deve:'",
    );
    accepted(&painel, "aceitar", r#"{"texto": "ok", "marcas": {}}"#);
    let line = row(&project);
    assert!(line.ends_with("| painel | ok |  |"), "{line}");
}
