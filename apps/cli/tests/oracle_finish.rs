//! A conclusão confere cada evidência, e não só `evidence_result: passed` (SPEC-110, RF-14, RF-16,
//! RN-05, RN-06).

mod aval;
mod common;
mod oracle_fixture;

use common::detail_fixture::write_file;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const PHOTO: &str = "foto.pdf";
const OTHER_SOURCE: &str = "saida.txt";
const FINISH: [&str; 4] = ["task", "finish", SPEC, TASK];
const ADVANCE: [&str; 4] = ["task", "advance", SPEC, TASK];
const CRITERIA: &str = "critérios: 1 de TASK-01";
const CHANGED: &str = "outra.png: mudou depois da aprovação da máquina";

/// Evidência que só o usuário decide: texto, arquivo e motivo.
fn user_cases() -> [(String, &'static str, &'static str); 3] {
    [
        (video(), "demo.webm", "vídeo"),
        (manual(PHOTO), PHOTO, "manual"),
        (bare_print(), "tela.png", "print sem acompanhante"),
    ]
}

fn result(project: &Project) -> String {
    field(project, TASK, "evidence_result")
}

/// O `finish` recusa e o `task advance` para, os dois citando a evidência e o motivo.
#[track_caller]
fn both_refuse(project: &Project, name: &str, reason: &str) {
    let refused = expect(project, &FINISH, 1);
    let detail = format!("EV-01 {name}: sem conferência válida ({reason})");
    assert_has(&refused, &detail);
    let stopped = expect(project, &ADVANCE, STOP_USER);
    let waiting = format!("aguardando conferência do usuário: TASK-01 (EV-01, {reason})");
    assert_has(&line_of(&stopped, "Parar:"), &waiting);
    assert_eq!(result(project), "pending");
}

/// A evidência do usuário já aceita por ele e a finalização com `evidence_result: passed`.
fn accepted(evidence: &str) -> Project {
    let project = under_aval(PRINTS, COORDINATOR, evidence);
    put_evidence(&project, TASK, PHOTO, "foto");
    finalize_evidences(&project);
    accept(&project, "EV-01");
    assert_eq!(result(&project), "passed");
    project
}

/// Dois prints aprovados pela máquina, com o conteúdo de `outra.png` trocado depois do `passed`.
fn with_a_changed_print() -> Project {
    let second = print("outra", Some(GOOD_SCREEN)).replace(IMAGE, OTHER_SOURCE);
    let both = format!("{}{second}", approved_print());
    let project = under_aval(PRINTS, COORDINATOR, &both);
    finalize_evidences(&project);
    assert_eq!(result(&project), "passed");
    swap_print(&project, "outra", OTHER_SOURCE);
    project
}

/// Troca a origem e a imagem gravada, com o acompanhante depois dela, como o comando do print.
fn swap_print(project: &Project, name: &str, source: &str) {
    write_file(project, source, "PNG9");
    put_evidence(project, TASK, &format!("{name}.png"), "PNG9");
    let companion = format!("{name}.estrutura.yml");
    put_evidence(project, TASK, &companion, RIGHT_SCREEN);
}

fn ask_autonomous(project: &Project, id: &str) {
    let mut args = vec!["task", "evidence", SPEC, TASK, "--reviewed", id];
    args.extend(["--origem", "autonoma"]);
    expect(project, &args, 0);
}

#[test]
fn another_origin_request_does_not_free_a_changed_evidence() {
    let second = format!("EV-02 {CHANGED}");
    let project = with_a_changed_print();
    ask_autonomous(&project, "EV-01");
    assert_has(&expect(&project, &FINISH, 1), &second);
    let text = expect(&project, &ADVANCE, STOP_AGENT);
    assert_has(&line_of(&text, "Parar:"), CRITERIA);
    let marks: Vec<String> = rows(&project, TASK)
        .iter()
        .filter(|row| row.id == "EV-02")
        .map(|row| format!("{} {}", row.mark, row.origin))
        .collect();
    let judged_again = ["conferida oraculo", "retirada oraculo", "conferida oraculo"];
    assert_eq!(marks, judged_again);

    let project = with_a_changed_print();
    ask_autonomous(&project, "EV-01");
    revoke(&project);
    assert_has(&expect(&project, &FINISH, 1), &second);
    let text = expect(&project, &ADVANCE, STOP_AGENT);
    assert_has(&line_of(&text, "Parar:"), "EV-02 a conferir");
}

#[test]
fn withdrawn_approval_reopens_the_result() {
    let project = with_a_changed_print();
    swap_print(&project, "tela", IMAGE);
    ask_autonomous(&project, "EV-01");
    assert_eq!(result(&project), "pending");
    let expected = ["conferida", "conferida", "retirada", "conferida"];
    let marks: Vec<String> = rows(&project, TASK)
        .into_iter()
        .map(|row| row.mark)
        .collect();
    assert_eq!(marks, expected);
    revoke(&project);
    let refused = expect(&project, &FINISH, 1);
    assert_has(&refused, &format!("EV-02 {CHANGED}"));
    assert_has(&refused, "evidence_result 'pending'");
}

#[test]
fn manual_finished_before_the_aval_waits_for_the_user() {
    for review in [COORDINATOR, USER] {
        let project = marked(PRINTS, review, &manual(PHOTO));
        put_evidence(&project, TASK, PHOTO, "foto");
        finalize_evidences(&project);
        assert_eq!(result(&project), "passed");
        grant(&project);
        both_refuse(&project, PHOTO, "manual");
        accept(&project, "EV-01");
        let text = expect(&project, &ADVANCE, STOP_AGENT);
        assert_has(&line_of(&text, "Parar:"), CRITERIA);
    }
}

#[test]
fn accepted_evidence_swapped_after_passed_is_refused() {
    for (evidence, name, reason) in user_cases() {
        let project = accepted(&evidence);
        write_file(&project, IMAGE, "PNG2");
        put_evidence(&project, TASK, name, "PNG2");
        both_refuse(&project, name, reason);
    }
}

#[test]
fn undo_after_passed_is_refused() {
    for (evidence, name, reason) in user_cases() {
        let project = accepted(&evidence);
        let mut args = vec!["task", "evidence", SPEC, TASK, "--undo", "EV-01"];
        args.extend(["--motivo", "era de outra tela"]);
        expect(&project, &args, 0);
        both_refuse(&project, name, reason);
    }
}
