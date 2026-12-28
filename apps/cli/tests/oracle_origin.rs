//! Origem autônoma em tarefa marcada e aceite da evidência manual sob o aval (SPEC-110, RF-15, RF-16,
//! CT-14, CT-15).

mod aval;
mod common;
mod oracle_fixture;

use common::detail_fixture::write_file;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const PHOTO: &str = "foto.pdf";
const NOTHING: &str = "Nada foi registrado.";

fn autonomous<'a>(ids: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["task", "evidence", SPEC, TASK];
    for id in ids {
        args.extend(["--reviewed", *id]);
    }
    args.extend(["--origem", "autonoma"]);
    args
}

#[track_caller]
fn refused(project: &Project, ids: &[&str], reason: &str) {
    let before = rows(project, TASK);
    let text = expect(project, &autonomous(ids), 1);
    assert_has(&text, reason);
    assert!(text.trim_end().ends_with(NOTHING), "{}", masked(&text));
    assert_eq!(rows(project, TASK), before);
}

#[test]
fn ct14_autonomous_origin_is_refused() {
    let cases = [
        (video(), 0, "EV-01 demo.webm: vídeo"),
        (manual(PHOTO), 0, "EV-01 foto.pdf: manual"),
        (refused_print(), 1, "EV-01 tela.png: o Trecho não apareceu"),
    ];
    for (evidence, generated, reason) in cases {
        let project = under_aval(PRINTS, COORDINATOR, &evidence);
        put_evidence(&project, TASK, PHOTO, "foto");
        ahead(&project, generated);
        refused(&project, &["EV-01"], reason);
    }
    // gerada antes do aval, para a boa ainda não ter linha
    let both = marked(
        PRINTS,
        COORDINATOR,
        &format!("{}{}", approved_print(), video()),
    );
    ahead(&both, 0);
    grant(&both);
    refused(&both, &["EV-01", "EV-02"], "EV-02 demo.webm: vídeo");
    assert_eq!(rows(&both, TASK), []);
}

#[test]
fn ct14_autonomous_origin_records_the_oracle() {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    ahead(&project, 0);
    grant(&project);
    expect(&project, &autonomous(&["EV-01"]), 0);
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
    assert_eq!(status(&project, TASK), "executed");
}

#[test]
fn ct14_unmarked_task_keeps_the_autonomous_origin() {
    let project = project(PRINTS, COORDINATOR);
    add_task(&project, TASK, false, &approved_print());
    grant(&project);
    ahead(&project, 0);
    expect(&project, &autonomous(&["EV-01"]), 0);
    assert_eq!(marks(&project, TASK), ["conferida autonoma"]);
}

#[test]
fn oracle_line_has_a_fixed_text_and_no_marks() {
    let must = "  - Deve:\n    1. A tela mostra o aviso.\n";
    let evidence = format!("{}{must}", approved_print());
    let project = marked(PRINTS, COORDINATOR, &evidence);
    ahead(&project, 0);
    grant(&project);
    let mut with_marks = autonomous(&["EV-01"]);
    with_marks.extend(["--marcas", "1:ok"]);
    let before = aval::snapshot(&project);
    let text = expect(&project, &with_marks, 2);
    assert_has(&text, "cannot be used with '--marcas");
    assert!(aval::snapshot(&project) == before, "a recusa gravou");

    let mut with_text = autonomous(&["EV-01"]);
    with_text.extend(["--motivo", "eu olhei e está certo"]);
    expect(&project, &with_text, 0);
    let rows = rows(&project, TASK);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].origin, "oraculo");
    assert_eq!(rows[0].text, "aprovada pela máquina");
    assert_eq!(rows[0].items, "");
}

/// Texto da TASK-02 que gera o mesmo print da TASK-01 pelo índice.
fn copied_print() -> String {
    format!("{}  - Depende: `valor.txt`\n", bare_print())
}

const COPIED: &str = "reaproveitada de SPEC-001 TASK-01 EV-01";
const HEADER: &str = "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n";

/// Origem da linha que a tarefa copiada recebe quando a da TASK-01 veio da TASK-09.
fn carried_from(source: &str, is_marked: bool) -> Vec<String> {
    let project = project(PRINTS, COORDINATOR);
    add_task(&project, TASK, false, &copied_print());
    ahead(&project, 0);
    accept_without_aval(&project);
    let hash = rows(&project, TASK)[0].hash.clone();
    let row = |origin: &str, text: &str| {
        format!("{HEADER}| EV-01 | tela.png | conferida | {hash} | 2026-12-28T00:00:00Z | {origin} | {text} |  |\n")
    };
    let path = |id: &str| format!("{}/conferencias.md", folder(id));
    write_file(&project, &path("TASK-09"), &row(source, "vista"));
    let chained = row("reaproveitada", "reaproveitada de SPEC-001 TASK-09 EV-01");
    write_file(&project, &path(TASK), &chained);
    add_task(&project, "TASK-02", is_marked, &copied_print());
    let text = ahead_of(&project, "TASK-02", 0);
    assert_has(&text, COPIED);
    marks(&project, "TASK-02")
}

fn accept_without_aval(project: &Project) {
    let args = ["task", "evidence", SPEC, TASK, "--reviewed", "EV-01"];
    expect(project, &args, 0);
}

#[test]
fn copy_born_from_the_agent_does_not_reach_a_marked_task() {
    for source in ["autonoma", "oraculo", "reaproveitada"] {
        assert_eq!(carried_from(source, true), Vec::<String>::new(), "{source}");
    }
    for source in ["chat", "painel"] {
        let carried = carried_from(source, true);
        assert_eq!(carried, ["conferida reaproveitada"], "{source}");
    }
    let unmarked = carried_from("autonoma", false);
    assert_eq!(unmarked, ["conferida reaproveitada"]);
}

#[test]
fn copy_does_not_undo_the_rejection_of_the_user() {
    let project = project(PRINTS, COORDINATOR);
    add_task(&project, TASK, true, &copied_print());
    ahead(&project, 0);
    accept_without_aval(&project);
    grant(&project);
    let mut args = vec!["task", "evidence", SPEC, "TASK-02"];
    args.extend(["--rejected", "EV-01", "--motivo", "cor errada"]);
    add_task(&project, "TASK-02", true, &copied_print());
    ahead_of(&project, "TASK-02", 0);
    assert_eq!(marks(&project, "TASK-02"), ["conferida reaproveitada"]);
    expect(&project, &args, 0);
    let text = ahead_of(&project, "TASK-02", 0);
    assert_has(&text, COPIED);
    assert_eq!(
        marks(&project, "TASK-02"),
        ["conferida reaproveitada", "recusada chat"]
    );
}

#[cfg(painel_bundle)]
fn accept_in_the_panel(project: &Project) {
    use common::painel_http::{body_text, page_token, post, start, trusted, REVIEW_ROUTE};
    let panel = start(project.root());
    let token = page_token(panel.address);
    let response = post(
        panel.address,
        &format!("{REVIEW_ROUTE}/aceitar"),
        &trusted(panel.address, "127.0.0.1", &token),
        r#"{"texto": "a foto está certa"}"#,
    );
    let answer = masked(&body_text(&response));
    assert!(response.status().contains(" 200 "), "{answer}");
}

#[cfg(painel_bundle)]
#[test]
fn ct15_manual_evidence_waits_for_the_user() {
    for review in [COORDINATOR, USER] {
        let project = under_aval(PRINTS, review, &manual(PHOTO));
        put_evidence(&project, TASK, PHOTO, "foto");
        finalize_evidences(&project);
        assert_eq!(field(&project, TASK, "evidence_result"), "pending");
        assert_eq!(rows(&project, TASK), []);
        accept_in_the_panel(&project);
        assert_eq!(marks(&project, TASK), ["conferida painel"]);
        assert_eq!(field(&project, TASK, "evidence_result"), "passed");
        let args = ["task", "advance", SPEC, TASK];
        let text = expect(&project, &args, STOP_AGENT);
        assert_has(&line_of(&text, "Parar:"), "critérios: 1 de TASK-01");
    }
}

#[test]
fn ct15_without_aval_or_mark_the_manual_file_is_enough() {
    let without_aval = marked(PRINTS, COORDINATOR, &manual(PHOTO));
    let unmarked = project(PRINTS, COORDINATOR);
    add_task(&unmarked, TASK, false, &manual(PHOTO));
    grant(&unmarked);
    for project in [without_aval, unmarked] {
        put_evidence(&project, TASK, PHOTO, "foto");
        finalize_evidences(&project);
        assert_eq!(field(&project, TASK, "evidence_result"), "passed");
        assert_eq!(rows(&project, TASK), []);
    }
}
