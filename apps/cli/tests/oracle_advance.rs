//! Avanço da tarefa e retomada da condução sem repetir a parada, com a versão no comando sugerido
//! (SPEC-110, RF-13, RF-14, RF-17).

mod aval;
mod common;
mod oracle_fixture;

use aval::snapshot;
use common::detail_fixture::task_file;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const PHOTO: &str = "foto.pdf";
const ADVANCE: [&str; 4] = ["task", "advance", SPEC, TASK];
const RUN: [&str; 3] = ["conduct", "run", SPEC];
const CHECK: [&str; 5] = ["task", "oracle", "check", SPEC, TASK];
const REVIEWS: [&str; 4] = ["task", "reviews", SPEC, TASK];

/// O vídeo com `coordenador` e a manual com `usuario`, já gerados sob o aval, com o motivo de cada um.
fn waiting_cases() -> [(Project, &'static str); 2] {
    let cases = [
        (video(), COORDINATOR, "EV-01, vídeo"),
        (manual(PHOTO), USER, "EV-01, manual"),
    ];
    cases.map(|(evidence, review, reason)| {
        let project = under_aval(PRINTS, review, &evidence);
        put_evidence(&project, TASK, PHOTO, "foto");
        baselined_ahead(&project);
        (project, reason)
    })
}

#[test]
fn run_twice_does_not_repeat() {
    for validating in [false, true] {
        for (project, reason) in waiting_cases() {
            if validating {
                set_pending_validation(&project, TASK);
            }
            let first = expect(&project, &RUN, STOP_USER);
            let before = snapshot(&project);
            let second = expect(&project, &RUN, STOP_USER);
            let stop = line_of(&first, "Parar:");
            assert_has(&stop, reason);
            assert_eq!(line_of(&second, "Parar:"), stop);
            assert_lacks(&first, "o portão se repetiu");
            assert_lacks(&second, "o portão se repetiu");
            assert!(snapshot(&project) == before, "a segunda chamada gravou");
        }
    }
}

#[test]
fn advance_twice_does_not_repeat() {
    for (project, reason) in waiting_cases() {
        let files = || {
            ["conferencias.md", "registro.md"].map(|name| {
                let path = project.root().join(folder(TASK)).join(name);
                std::fs::read_to_string(path).unwrap_or_default()
            })
        };
        let first = expect(&project, &ADVANCE, STOP_USER);
        let before = files();
        let second = expect(&project, &ADVANCE, STOP_USER);
        let stop = line_of(&first, "Parar:");
        assert_has(&stop, reason);
        assert_eq!(line_of(&second, "Parar:"), stop);
        assert_eq!(files(), before);
    }
}

#[test]
fn aval_given_later_is_recorded_by_the_advance() {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    baselined_ahead(&project);
    assert_eq!(status(&project, TASK), "awaiting_review");
    grant(&project);
    let text = expect(&project, &ADVANCE, STOP_AGENT);
    assert_has(&line_of(&text, "Parar:"), "critérios: 1 de TASK-01");
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
}

/// `task evidence <SPEC> <TASK> --reviewed <EV-NN> --version <versão>`.
const ACCEPT_WORDS: usize = 8;

/// O comando de aceite do texto, com `id` no lugar de `<EV-NN>` ou de `<EV-NN|arquivo>`.
fn accept_command(text: &str, id: &str) -> Vec<String> {
    let start = text
        .find("vostok task evidence")
        .expect("comando de aceite no texto");
    let words = text[start..].split_whitespace().skip(1);
    words
        .take_while(|word| *word != "ou")
        .map(|word| {
            word.trim_end_matches([';', ':'])
                .replace("<EV-NN|arquivo>", id)
                .replace("<EV-NN>", id)
        })
        .take(ACCEPT_WORDS)
        .chain(["--motivo".to_string(), "está certo".to_string()])
        .collect()
}

/// Roda o aceite sugerido como está escrito e devolve a saída.
#[track_caller]
fn run_suggested(project: &Project, text: &str, id: &str) -> String {
    let command = accept_command(text, id);
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    expect(project, &command, 0)
}

#[test]
fn next_step_brings_the_version() {
    for (args, code) in [(&CHECK[..], 4), (&ADVANCE[..], 4), (&RUN[..], 4)] {
        let project = under_aval(PRINTS, COORDINATOR, &video());
        baselined_ahead(&project);
        let shown = line_of(&expect(&project, &REVIEWS, 0), "Versão: ");
        let version = shown.split_whitespace().nth(1).unwrap();
        let next = line_of(&expect(&project, args, code), "Próximo:");
        assert_has(&next, &format!("--reviewed <EV-NN> --version {version}"));
        run_suggested(&project, &next, "EV-01");
        assert_eq!(marks(&project, TASK), ["conferida chat"]);
    }
    let project = marked(PRINTS, USER, &video());
    baselined_ahead(&project);
    for (args, code) in [(&CHECK[..], 4), (&ADVANCE[..], 4), (&RUN[..], 1)] {
        assert_lacks(&expect(&project, args, code), "--version");
    }
}

#[test]
fn rejected_evidence_goes_back_to_the_agent() {
    for review in [COORDINATOR, USER] {
        let project = under_aval(PRINTS, review, &approved_print());
        baselined_ahead(&project);
        reject(&project, "EV-01");
        let text = expect(&project, &ADVANCE, STOP_AGENT);
        let stop = line_of(&text, "Parar:");
        assert_has(&stop, "EV-01 recusada(s) pelo usuário");
        assert_has(&line_of(&text, "Próximo:"), "refazer EV-01");
        assert_has(&task_file(&project, TASK, "conferencias.md"), "cor errada");
    }
}

/// Início das duas linhas que sugerem o aceite na geração e no aceite parcial.
const UNREVIEWED: &str = "Evidências sem conferência humana;";
const TO_REVIEW: &str = "Evidências a conferir (";

fn two_videos() -> String {
    let second = video().replace("demo.webm", "outra.webm");
    format!("{}{second}", video())
}

#[test]
fn every_accept_text_brings_the_version() {
    for review in [COORDINATOR, USER] {
        let project = under_aval(PRINTS, review, &two_videos());
        let line = line_of(&baselined_ahead(&project), TO_REVIEW);
        assert_has(&line, "--reviewed <EV-NN|arquivo> --version ");
        let partial = run_suggested(&project, &line, "EV-01");
        let line = line_of(&partial, UNREVIEWED);
        assert_has(&line, "--reviewed <EV-NN|arquivo> --version ");
        run_suggested(&project, &line, "EV-02");
        assert_eq!(status(&project, TASK), "executed");

        let project = under_aval(PRINTS, review, &video());
        let line = line_of(&finalize_evidences(&project), UNREVIEWED);
        assert_has(&line, "--reviewed <EV-NN|arquivo> --version ");
        run_suggested(&project, &line, "EV-01");
        assert_eq!(field(&project, TASK, "evidence_result"), "passed");
    }
    let project = marked(PRINTS, USER, &video());
    let line = line_of(&baselined_ahead(&project), TO_REVIEW);
    assert_lacks(&line, "--version");
}

#[test]
fn missing_manual_file_comes_before_the_accept() {
    let evidences = format!("{}{}", approved_print(), manual(PHOTO));
    let project = marked(PRINTS, COORDINATOR, &evidences);
    finalize_evidences(&project);
    assert_eq!(field(&project, TASK, "evidence_result"), "pending");
    aval::conduct_grant(&project, "SPEC-001/TASK-01", "done");
    let text = expect(&project, &ADVANCE, STOP_USER);
    assert_eq!(
        line_of(&text, "Parar:"),
        "Parar: evidências: falta testar EV-02"
    );
    let next = line_of(&text, "Próximo:");
    assert_has(
        &next,
        "pedir ao usuário o teste de EV-02 (vostok task manual SPEC-001 TASK-01)",
    );
    assert_lacks(&next, "--origem autonoma");
    put_evidence(&project, TASK, PHOTO, "foto");
    expect(&project, &["task", "evidence", SPEC, TASK], 0);
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
    accept(&project, "EV-02");
    assert_eq!(field(&project, TASK, "evidence_result"), "passed");
}
