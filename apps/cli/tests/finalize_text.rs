//! Texto dos documentos finais: o cartão "Resultado" e o negrito com código (SPEC-129, RF-03, RF-04).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{full_project, passes, read, spec_with, write_spec, write_task};
use common::Project;

const CONTENT: &str = "vostok/work/finalize/SPEC-001/content.md";
const EXECUTIVE: &str = "vostok/work/finalize/SPEC-001/executivo.html";
const TECHNICAL: &str = "vostok/work/finalize/SPEC-001/tecnico.html";
const TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const TEMPLATE_COMMENT: &str = "começando pelo nome dela em **negrito**. -->";
const CREATE: [&str; 3] = ["finalize", "create", "SPEC-001"];

fn value_of<'a>(name: &str, delivered: &'a str) -> &'a str {
    match name {
        "EXEC_DELIVERED" => delivered,
        "EXEC_VALUE_INDICATOR" | "TECH_NUMBERS" => "Não se aplica.",
        "EXEC_NUMBERS" => "- **2** tarefas concluídas",
        "TECH_OPERATION" => "1. Rodar `vostok finalize build`.",
        "TECH_CODE_MAP" => {
            "| Caminho | Papel | Testes |\n|---|---|---|\n| `src/novo.rs` | novo | `novo_` |"
        }
        "EVIDENCE_COVERAGE" => {
            "| ID | O que foi verificado | Evidência |\n|---|---|---|\n| RF-01, RF-02 | saída | TASK-01 / saida.txt |"
        }
        _ => "Texto.",
    }
}

/// Troca cada variável `#{NOME}` pelo valor dela, sem mexer no comentário do modelo ao redor.
fn fill(content: &str, delivered: &str) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some((before, tail)) = rest.split_once("#{") {
        let (name, after) = tail.split_once('}').expect("variável sem fechamento");
        out.push_str(before);
        out.push_str(value_of(name, delivered));
        rest = after;
    }
    out.push_str(rest);
    out
}

fn build(project: &Project) -> (String, String) {
    passes(project, &["finalize", "build", "SPEC-001"]);
    (read(project, EXECUTIVE), read(project, TECHNICAL))
}

fn full_executive(delivered: &str) -> String {
    let project = full_project();
    write_spec(&project);
    write_task(
        &project,
        "SPEC-001/TASK-01",
        "TASK-01",
        "done",
        "RF-01, RF-02",
    );
    passes(&project, &CREATE);
    let content = read(&project, CONTENT);
    assert!(content.contains(TEMPLATE_COMMENT), "{content}");
    write_file(&project, CONTENT, &fill(&content, delivered));
    build(&project).0
}

fn light_project(title: &str, executive: &str, technical: &str) -> Project {
    let project = spec_with(&["done"]);
    let state = format!("id: TASK-01\ntitle: \"{title}\"\nstatus: done\ncovers: [RF-01]\n");
    for (name, text) in [
        ("estado.yml", state.as_str()),
        ("executivo.md", executive),
        ("tecnico.md", technical),
    ] {
        write_file(&project, &format!("{TASK}/{name}"), text);
    }
    passes(&project, &CREATE);
    project
}

fn card(html: &str) -> &str {
    let (_, tail) = html
        .split_once("<h2 class=\"card-title\">Resultado</h2><b class=\"card-value\">")
        .expect("cartão Resultado");
    let (value, _) = tail.split_once("</b>").expect("valor do cartão");
    println!("cartão Resultado: {value}");
    value
}

#[track_caller]
fn assert_shows(file: &str, html: &str, expected: &str) {
    let line = html.lines().find(|line| line.contains(expected));
    let line = line.unwrap_or_else(|| panic!("falta {expected:?} em {file}:\n{html}"));
    println!("{file}: {line}");
}

#[test]
fn card_without_indicator_shows_the_first_delivery() {
    assert_eq!(
        card(&full_executive("**Painel novo.** Texto.")),
        "Painel novo"
    );
}

#[test]
fn card_without_highlight_says_delivery_done() {
    assert_eq!(card(&full_executive("Texto.")), "Entrega concluída");
}

/// Pela finalização leve: a validação completa recusa código no executivo.
#[test]
fn card_drops_the_backticks_of_the_name() {
    let project = light_project("Comando `vostok x`", "Resumo.", "Detalhe.");
    assert_eq!(card(&build(&project).0), "Comando vostok x");
}

#[test]
fn bold_around_code_is_formatted_in_both_documents() {
    let project = light_project(
        "Tarefa",
        "Agora **usa `vostok x` de novo** e **sem código**.",
        "Traz **o `campo` novo**.",
    );
    let (executive, technical) = build(&project);
    assert_shows(
        "executivo.html",
        &executive,
        "<strong>usa <code>vostok x</code> de novo</strong>",
    );
    assert_shows("executivo.html", &executive, "<strong>sem código</strong>");
    assert_shows(
        "tecnico.html",
        &technical,
        "<strong>o <code>campo</code> novo</strong>",
    );
}

#[test]
fn bold_keeps_asterisks_inside_code() {
    let project = light_project(
        "Tarefa",
        "Mantém `a**b**` e **`**kwargs` aceito**.",
        "Uma crase ` solta com **negrito**.",
    );
    let (executive, technical) = build(&project);
    assert_shows("executivo.html", &executive, "<code>a**b**</code>");
    assert_shows(
        "executivo.html",
        &executive,
        "<strong><code>**kwargs</code> aceito</strong>",
    );
    assert_shows(
        "tecnico.html",
        &technical,
        "Uma crase ` solta com <strong>negrito</strong>.",
    );
    assert!(!executive.contains('\u{E000}'), "{executive}");
}
