//! `GET /api/configuracoes` com categorias, nível e subgrupo em cada chave (SPEC-117, RF-88, CT-65, CB-32).
#![cfg(feature = "painel")]

mod common;

use std::fs;

use serde_json::{json, Value};
use vostok::harness::Harness;
use vostok::painel::read::route;
use vostok::painel::Painel;

/// Projeto novo com `documents.font.body`, chave que o catálogo não conhece, e a resposta da rota.
fn reading() -> Value {
    let project = common::Project::new();
    let documents = project.harness().join("config/documents.yml");
    let content = fs::read_to_string(&documents).unwrap();
    assert!(content.contains("font:\n"));
    fs::write(
        &documents,
        content.replacen("font:\n", "font:\n  body: \"Inter, sans-serif\"\n", 1),
    )
    .unwrap();
    let painel = Painel::new(&Harness {
        root: project.harness(),
    })
    .unwrap();
    let reply = route(&painel, &["api", "configuracoes"], "").expect("rota existe");
    assert_eq!(reply.status, 200);
    serde_json::from_slice(&reply.body).unwrap()
}

fn key<'a>(reading: &'a Value, name: &str) -> &'a Value {
    reading["chaves"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["chave"] == name)
        .unwrap_or_else(|| panic!("sem {name}"))
}

#[test]
fn categorias_replace_grupos_with_the_nine() {
    let reading = reading();
    assert!(reading.get("grupos").is_none());
    let names: Vec<&str> = reading["categorias"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["nome"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Painel e projeto",
            "Agentes e modelos",
            "Revisões",
            "Condução",
            "Execução",
            "Evidências",
            "Documentos finais",
            "Memória e contexto",
            "Pastas e formato"
        ]
    );
    assert_eq!(reading["categorias"][0]["ancora"], "painel");
    assert_eq!(
        reading["categorias"][0]["resumo"],
        "Porta, ferramenta de IA"
    );
    assert!(reading["chaves"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item.get("grupo").is_none()));
}

#[test]
fn every_key_carries_categoria_nivel_and_subgrupo() {
    let reading = reading();
    for item in reading["chaves"].as_array().unwrap() {
        let name = item["chave"].as_str().unwrap();
        assert!(
            !item["categoria"].as_str().unwrap_or("").is_empty(),
            "{name}"
        );
        match item["nivel"].as_str() {
            Some("essencial") => assert!(item["subgrupo"].is_null(), "{name}"),
            Some("avancado") => assert!(item["subgrupo"].is_string(), "{name}"),
            other => panic!("{name}: nível {other:?}"),
        }
    }
    let port = key(&reading, "main.panel_port");
    assert_eq!(port["categoria"], "Painel e projeto");
    assert_eq!(port["nivel"], "essencial");
    let specs = key(&reading, "main.paths.specs");
    assert_eq!(specs["categoria"], "Pastas e formato");
    assert_eq!(specs["nivel"], "avancado");
    assert_eq!(specs["subgrupo"], "Pastas do harness");
}

#[test]
fn font_body_outside_the_catalog_is_advanced_in_documents_theme() {
    let reading = reading();
    let body = key(&reading, "documents.font.body");
    assert_eq!(body["catalogo"], false);
    assert_eq!(body["categoria"], "Documentos finais");
    assert_eq!(body["nivel"], "avancado");
    assert_eq!(body["subgrupo"], "Tema");
}

#[test]
fn question_skills_key_comes_with_category_level_and_default() {
    let reading = reading();
    let skills = key(&reading, "main.questions.skills");
    assert_eq!(skills["tipo"], "lista");
    assert_eq!(skills["arquivo"], "main.yml");
    assert_eq!(skills["categoria"], "Agentes e modelos");
    assert_eq!(skills["nivel"], "essencial");
    assert_eq!(skills["rotulo"], "Skills com perguntas no arquivo");
    assert_eq!(skills["valor"], json!(["refine-spec", "refine-project"]));
}
