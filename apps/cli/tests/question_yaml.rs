//! Testes do leitor e do gravador do subconjunto de YAML do arquivo de perguntas (SPEC-105).

use serde_json::{json, Value};
use vostok::commands::question::yaml::{emit, parse};

fn error_of(text: &str) -> String {
    parse(text)
        .expect_err("o YAML deveria ser recusado")
        .to_string()
}

#[test]
fn parses_block_maps_and_lists() {
    let value = parse("nome: x\nitens:\n  - titulo: a\n    peso: b\n  - titulo: c\n").unwrap();
    assert_eq!(
        value,
        json!({"nome": "x", "itens": [{"titulo": "a", "peso": "b"}, {"titulo": "c"}]})
    );
}

#[test]
fn parses_flow_maps_and_lists() {
    let value = parse("op: { id: A, rotulo: \"X, Y\" }\nspecs: [SPEC-105, SPEC-110]\n").unwrap();
    assert_eq!(
        value,
        json!({"op": {"id": "A", "rotulo": "X, Y"}, "specs": ["SPEC-105", "SPEC-110"]})
    );
}

#[test]
fn parses_double_and_single_quoted_escapes() {
    let value = parse("a: \"x\\\"y\\\\z\\nw\\tv\"\nb: 'it''s'\n").unwrap();
    assert_eq!(value, json!({"a": "x\"y\\z\nw\tv", "b": "it's"}));
}

#[test]
fn parses_literal_block() {
    let value = parse("antes: |\n  a\n  b\ndepois: x\n").unwrap();
    assert_eq!(value, json!({"antes": "a\nb", "depois": "x"}));
}

#[test]
fn ignores_comments_outside_quotes() {
    let value = parse("# topo\na: 1   # fim\nb: \"x # y\"\n").unwrap();
    assert_eq!(value, json!({"a": "1", "b": "x # y"}));
}

#[test]
fn keeps_numbers_and_dates_as_text() {
    let value = parse("rodada: 1\ndata: 2026-12-19T19:30:00Z\n").unwrap();
    assert_eq!(
        value,
        json!({"rodada": "1", "data": "2026-12-19T19:30:00Z"})
    );
}

#[test]
fn empty_value_without_children_is_empty_text() {
    assert_eq!(parse("a:\nb: x\n").unwrap(), json!({"a": "", "b": "x"}));
}

#[test]
fn rejects_tabs_citing_the_line() {
    let message = error_of("a: 1\n\tb: 2\n");
    assert!(
        message.contains("linha 2") && message.contains("tabulação"),
        "{message}"
    );
}

#[test]
fn rejects_duplicate_keys_citing_the_line() {
    let message = error_of("a: 1\nb: 2\na: 3\n");
    assert!(message.contains("linha 3: chave repetida a"), "{message}");
}

#[test]
fn rejects_a_line_without_colon_citing_the_line() {
    let message = error_of("a: 1\nsem dois pontos\n");
    assert!(
        message.contains("linha 2: esperado \"chave: valor\""),
        "{message}"
    );
}

#[test]
fn emit_then_parse_returns_the_same_value() {
    let value: Value = json!({
        "texto": "linha 1\nlinha \"2\" com \\ barra\ttab",
        "vazia": [],
        "mapa": {},
        "perguntas": [
            {"id": "Q-01", "opcoes": [{"id": "A", "rotulo": "x, y"}], "respostas": []},
            {"id": "Q-02", "depende": {"pergunta": "Q-01"}}
        ],
        "simples": ["a", "b"]
    });
    let text = emit(&value);
    assert!(text.ends_with('\n'), "{text}");
    assert_eq!(parse(&text).unwrap(), value, "{text}");
}
