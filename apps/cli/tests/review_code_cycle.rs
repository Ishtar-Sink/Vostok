//! Revisão do código na onda, no avanço e no `finish` (SPEC-130, TASK-07).

mod common;

use common::code_review::*;
use common::detail_fixture::{task_file, write_file};
use common::Project;
use serde_json::Value;

const CLOSE: [&str; 5] = ["task", "wave", "close", "SPEC-001", "1"];
const ADVANCE: [&str; 4] = ["task", "advance", "SPEC-001", TASK];
const WAVE_ADVANCE: [&str; 5] = ["task", "wave", "advance", "SPEC-001", "1"];
const REVIEWERS: &str =
    "diff_reviewers:\n  revisor:\n    quando: [\"*.txt\"]\n    momento: after_check\n";
const NOTICE: &str =
    "Revisão do código da TASK-01 não rodou: falta o git ou o commit de base, então não há diff.";
const AHEAD: &str = "evidências antecipadas";
const FIRST_ROUND: &str = "falta a rodada 1 do revisor na TASK-01";

fn recorded(project: &Project, input: &str, round: &str) {
    let (code, _, stderr) = record(project, input, &["--rodada", round]);
    assert_eq!(code, 0, "{stderr}");
}

fn state(project: &Project) -> String {
    task_file(project, TASK, "estado.yml")
}

fn json(project: &Project, args: &[&str]) -> Value {
    let (_, stdout, stderr) = shown(project, &[args, &["--json"]].concat(), None);
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}\n{stdout}{stderr}"))
}

/// Avança a tarefa e confere o código e o motivo da parada.
#[track_caller]
fn assert_advance(project: &Project, code: i32, reason: &str) -> String {
    let (got, stdout, stderr) = shown(project, &ADVANCE, None);
    assert_eq!(got, code, "{stdout}{stderr}");
    assert_has(&stdout, reason);
    stdout
}

/// O critério da cena não tem prova: o agente o marca, e a tarefa conclui.
#[track_caller]
fn assert_reaches_done(project: &Project) {
    let marked = ["task", "mark-criteria", "SPEC-001", TASK, "1"];
    shown(project, &ADVANCE, None);
    if !state(project).contains("status: done") {
        shown(project, &marked, None);
        shown(project, &ADVANCE, None);
    }
    assert_has(&state(project), "status: done");
}

#[test]
fn wave_close_asks_the_reviewer_before_the_evidence() {
    let project = running_wave(true);
    let (code, stdout, stderr) = shown(&project, &CLOSE, None);
    assert_eq!(code, 3, "{stdout}{stderr}");
    assert_has(&stdout, &format!("revisão do código: {FIRST_ROUND}"));
    assert_has(&stdout, "Próximo: vostok review brief diff SPEC-001 TASK-01 --persona revisor --rodada 1, passar o roteiro a um subagente revisor");
    assert_has(&stdout, "; depois, vostok task wave close SPEC-001 1");
    assert_lacks(&task_file(&project, TASK, "registro.md"), AHEAD);
}

#[test]
fn wave_close_generates_the_evidence_after_the_review() {
    let project = running_wave(true);
    write_file(&project, "vostok/config/reviews.yml", REVIEWERS);
    recorded(&project, NO_FINDINGS, "1");
    let (code, stdout, stderr) = shown(&project, &CLOSE, None);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_lacks(&stdout, "Personas after_check");
    assert_has(&task_file(&project, TASK, "registro.md"), AHEAD);
}

#[test]
fn wave_close_scope_finding_stops_for_the_user() {
    let project = running_wave(true);
    recorded(&project, &findings(&[("bloqueia", "sim")]), "1");
    let (code, stdout, stderr) = shown(&project, &CLOSE, None);
    assert_eq!(code, 4, "{stdout}{stderr}");
    let reason = "revisão do código: achados 1 do revisor para o usuário decidir";
    assert_has(&stdout, reason);
    assert_has(&stdout, "numa só pergunta");
    assert_has(&json(&project, &CLOSE).to_string(), reason);
}

#[test]
fn advance_asks_the_review_before_the_tests() {
    let project = executed(true);
    assert_advance(&project, 3, FIRST_ROUND);
    assert_has(&state(&project), "tests_result: null");
}

#[test]
fn advance_follows_each_state_of_the_finding() {
    let project = executed(true);
    recorded(&project, &findings(&[("bloqueia", "não")]), "1");
    assert_advance(&project, 3, "achados 1 do revisor para o agente corrigir");
    assert_eq!(decide(&project, "1", "corrigir", None).0, 0);
    assert_advance(
        &project,
        3,
        "achados 1 a corrigir; a diff não mudou desde a rodada 1",
    );
    write_file(&project, "a.txt", "um\ndois\ntres\n");
    assert_advance(&project, 3, "falta a rodada 2 do revisor na TASK-01");
    recorded(&project, &findings(&[("bloqueia", "não")]), "2");
    assert_advance(&project, 4, "achados 1 do revisor para o usuário decidir");
    assert_eq!(decide(&project, "1", "aceitar", Some("pode seguir")).0, 0);
    assert_reaches_done(&project);
}

#[test]
fn advance_takes_what_is_left_in_one_question() {
    let project = executed(true);
    recorded(&project, &findings(&[("bloqueia", "não")]), "1");
    assert_eq!(decide(&project, "1", "corrigir", None).0, 0);
    write_file(&project, "a.txt", "um\ndois\ntres\n");
    let both = [("bloqueia", "não"), ("bloqueia", "sim")];
    recorded(&project, &findings(&both), "2");
    let stdout = assert_advance(
        &project,
        4,
        "achados 1, 2 do revisor para o usuário decidir",
    );
    assert_eq!(stdout.matches("Parar:").count(), 1, "{stdout}");
}

#[test]
fn advance_decides_before_asking() {
    let project = executed(true);
    let both = [("bloqueia", "não"), ("bloqueia", "sim")];
    recorded(&project, &findings(&both), "1");
    assert_advance(&project, 3, "achados 1 do revisor para o agente corrigir");
    assert_eq!(decide(&project, "1", "corrigir", None).0, 0);
    assert_advance(&project, 4, "achados 2 do revisor para o usuário decidir");
}

#[test]
fn closed_review_does_not_reopen() {
    let project = executed(true);
    recorded(&project, NO_FINDINGS, "1");
    write_file(&project, "a.txt", "um\ndois\ntres\n");
    assert_reaches_done(&project);
}

#[test]
fn without_git_the_review_says_it_did_not_run() {
    for (project, args) in [
        (running_wave(false), &CLOSE[..]),
        (executed(false), &ADVANCE[..]),
        (executed(false), &WAVE_ADVANCE[..]),
    ] {
        let stdout = shown(&project, args, None).1;
        assert_eq!(stdout.matches(NOTICE).count(), 1, "{stdout}");
        assert_lacks(&stdout, "falta a rodada");
    }
    for (project, args) in [
        (running_wave(false), &CLOSE[..]),
        (executed(false), &ADVANCE[..]),
        (executed(false), &WAVE_ADVANCE[..]),
    ] {
        assert_eq!(json(&project, args)["avisos"], serde_json::json!([NOTICE]));
    }
}

#[test]
fn without_git_the_old_format_has_no_notice() {
    let legacy = |project: Project| {
        common::task_format::set_format(&project, FOLDER, false);
        project
    };
    for args in [&ADVANCE[..], &WAVE_ADVANCE[..]] {
        let stdout = shown(&legacy(executed(false)), args, None).1;
        assert_lacks(&stdout, "Revisão do código");
        let value = json(&legacy(executed(false)), args);
        assert!(value.get("avisos").is_none(), "{value}");
    }
    let stdout = shown(&legacy(running_wave(false)), &CLOSE, None).1;
    assert_lacks(&stdout, "Revisão do código");
}

#[test]
fn review_code_key_turns_it_off() {
    let off = executed(true);
    set_review(&off, "review:\n  code: false");
    let stdout = shown(&off, &ADVANCE, None).1;
    assert_lacks(&stdout, "falta a rodada");
    let off = executed(false);
    set_review(&off, "review:\n  code: false");
    assert_lacks(&shown(&off, &ADVANCE, None).1, "Revisão do código");
    let absent = executed(true);
    set_review(&absent, "review:\n  task: true");
    assert_advance(&absent, 3, FIRST_ROUND);
    let invalid = executed(true);
    set_review(&invalid, "review:\n  code: talvez");
    let (code, _, stderr) = shown(&invalid, &ADVANCE, None);
    assert_ne!(code, 0);
    assert_has(&stderr, "review.code");
    assert_has(&stderr, "talvez");
}

#[test]
fn finish_refuses_the_pending_review() {
    let project = executed(true);
    let before = state(&project);
    let (code, stdout, stderr) = shown(&project, &["task", "finish", "SPEC-001", TASK], None);
    assert_ne!(code, 0);
    let text = format!("{stdout}{stderr}");
    assert_has(&text, &format!("revisão do código: {FIRST_ROUND}"));
    assert_eq!(state(&project), before);
}
