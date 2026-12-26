//! Conferências da finalização: critérios no mapa, limite de falhas e documentos completos (SPEC-113, RF-19, RF-20, RF-21).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{
    fill_content, full_project, passes, read, run, spec_with, write_spec, write_task,
};
use common::Project;

const CONTENT: &str = "vostok/work/finalize/SPEC-001/content.md";
const FOLDER: &str = "vostok/work/finalize/SPEC-001";
const TECHNICAL_TEMPLATE: &str = "vostok/templates/finalize/technical.html";
const EVIDENCE_TEMPLATE: &str = "vostok/templates/finalize/evidence.html";
const DOCUMENTS: [&str; 3] = ["executivo.html", "tecnico.html", "evidencias.html"];
const CA_ROW: &str = "| CA-02 | atendido: dois | TASK-01 / saida.txt |";
const STOP: &str = "Parar: a validação falhou 3 vezes seguidas com o conteúdo mudado";
const CREATE: [&str; 3] = ["finalize", "create", "SPEC-001"];
const BUILD: [&str; 3] = ["finalize", "build", "SPEC-001"];

/// SPEC-001 com uma tarefa e o conteúdo dos três documentos preenchido.
fn authored() -> Project {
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
    edit(
        &project,
        CONTENT,
        concat!("#", "{TECH_CONTEXT}"),
        "Contexto próprio desta entrega.",
    );
    let content = read(&project, CONTENT);
    write_file(&project, CONTENT, &fill_content(&content, "Texto."));
    project
}

fn validate(project: &Project, content: &str) -> (i32, String, String) {
    write_file(project, CONTENT, content);
    run(project, &["finalize", "validate", "SPEC-001"])
}

fn edit(project: &Project, file: &str, from: &str, to: &str) {
    let content = read(project, file);
    assert!(content.contains(from), "falta {from:?} em {file}");
    write_file(project, file, &content.replacen(from, to, 1));
}

fn existing_documents(project: &Project) -> Vec<&'static str> {
    let folder = project.root().join(FOLDER);
    DOCUMENTS
        .into_iter()
        .filter(|name| folder.join(name).exists())
        .collect()
}

#[test]
fn ct20_each_criterion_needs_its_result() {
    let project = authored();
    let good = read(&project, CONTENT);
    assert!(good.contains(CA_ROW), "{good}");

    let (code, _, stderr) = validate(&project, &good.replace(CA_ROW, ""));
    assert_eq!(code, 1);
    assert!(
        stderr.contains("Mapa de cobertura (Evidências): falta CA-02"),
        "{stderr}"
    );

    let unclear = "| CA-02 | conferido na saída | TASK-01 / saida.txt |";
    let (code, _, stderr) = validate(&project, &good.replace(CA_ROW, unclear));
    assert_eq!(code, 1);
    assert!(stderr.contains("CA-02 sem resultado"), "{stderr}");

    let not_met = "| CA-02 | não atendido: faltou o vídeo | TASK-01 / saida.txt |";
    let (code, stdout, stderr) = validate(&project, &good.replace(CA_ROW, not_met));
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("Conteúdo de SPEC-001 válido"), "{stdout}");
}

#[track_caller]
fn assert_fails(project: &Project, content: &str, stops: bool) {
    let (code, _, stderr) = validate(project, content);
    assert_eq!(code, 1, "{stderr}");
    assert_eq!(stderr.contains(STOP), stops, "{stderr}");
    assert_eq!(stderr.contains("Parar:"), stops, "{stderr}");
}

#[test]
fn ct21_third_failure_in_a_row_asks_the_user() {
    let project = authored();
    let good = read(&project, CONTENT);
    let bad = |n: u32| good.replace(CA_ROW, &format!("| CA-02 | rascunho {n} | - |"));
    for n in [1, 1, 2, 2] {
        assert_fails(&project, &bad(n), false);
    }
    assert_fails(&project, &bad(3), true);
    assert_fails(&project, &bad(3), true);
    let (code, _, stderr) = validate(&project, &good);
    assert_eq!(code, 0, "{stderr}");
    assert_fails(&project, &bad(4), false);

    let light = spec_with(&["done"]);
    passes(&light, &CREATE);
    let original = read(&light, CONTENT);
    for n in 1..=3 {
        assert_fails(&light, &format!("{original}\n## Extra {n}\n"), false);
    }
}

#[test]
fn ct22_missing_section_is_listed() {
    let project = authored();
    let template = read(&project, TECHNICAL_TEMPLATE);
    edit(&project, TECHNICAL_TEMPLATE, concat!("#", "{CONTEXT}"), "");
    let (code, _, stderr) = run(&project, &BUILD);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("tecnico.html: seção \"## Contexto\""),
        "{stderr}"
    );
    assert!(!stderr.contains("executivo.html:"), "{stderr}");
    assert!(existing_documents(&project).is_empty());

    write_file(&project, TECHNICAL_TEMPLATE, &template);
    passes(&project, &BUILD);
    assert_eq!(existing_documents(&project), DOCUMENTS);
}

#[test]
fn ct22_missing_piece_is_listed() {
    let project = authored();
    edit(&project, EVIDENCE_TEMPLATE, concat!("#", "{ITEMS}"), "");
    let (code, _, stderr) = run(&project, &BUILD);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("evidencias.html: peça de TASK-01 / EV-01 / saida.txt"),
        "{stderr}"
    );
    assert!(!stderr.contains("seção"), "{stderr}");
}
