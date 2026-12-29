//! Caso de teste manual sem resultado nas listas, no lote e na onda (SPEC-135, RF-14, CT-14, CB-08, CB-09).

mod aval;
mod common;

use common::closing::SPEC;
use common::detail_fixture::{run, task_file, write_file};
use common::manual_fixture::*;
use common::Project;

const PRINTS: &str = "[print]";
const MANUALS: &str = "[manual]";
const BLOCK: [&str; 4] = ["--blocked", "EV-02", "--motivo", "sem o aparelho"];
const STOP_USER: i32 = 4;
const CLOSE: [&str; 5] = ["task", "wave", "close", SPEC, "1"];
const ADVANCE: [&str; 4] = ["task", "advance", SPEC, TASK];

fn generated(kinds: &str, evidences: &[&str]) -> Project {
    let p = running(kinds, evidences);
    ahead(&p);
    p
}

/// Exige o código de saída e devolve a saída padrão.
#[track_caller]
fn stops(p: &Project, args: &[&str], code: i32) -> String {
    let output = p.vostok().args(args).output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(code), "{stdout}{stderr}");
    stdout
}

#[track_caller]
fn finish_is_refused(p: &Project) {
    let (ok, stdout, _) = run(p, &["task", "finish", SPEC, TASK]);
    assert!(!ok, "{stdout}");
    assert_ne!(status(p), "done");
}

fn put_photo(p: &Project, bytes: &str) {
    write_file(p, &format!("{TASK_DIR}/evidencias/foto.png"), bytes);
}

/// `evidence_review: coordenador` com a condução liberada, em que o Coordenador confere as evidências.
fn grant_to_coordinator(p: &Project) {
    aval::write_spec(p, SPEC, "planned");
    let path = p.harness().join("config/autonomy.yml");
    let config = std::fs::read_to_string(&path).unwrap();
    let changed = config.replace("evidence_review: usuario", "evidence_review: coordenador");
    assert_ne!(config, changed);
    std::fs::write(&path, changed).unwrap();
    let grant = ["spec", "autonomy", "grant", SPEC, "--ate", "implemented"];
    let (ok, stdout, stderr) = run(p, &[grant.as_slice(), &["--motivo", "conduz"]].concat());
    assert!(ok, "{stdout}{stderr}");
}

#[test]
fn ct14_case_without_result_is_listed_and_asked() {
    plan_joins_what_each_case_waits_for();
    let p = generated(PRINTS, &[SCRIPT]);
    let text = reviews(&p);
    has(&text, "EV-02 (falta testar)");
    has(&text, "| - | TASK-01 | perguntar | falta testar: EV-02 |");
    lacks(&text, "| finalizar |");
    finish_is_refused(&p);
    decide(&p, &BLOCK);
    has(&reviews(&p), "| - | TASK-01 | aguardar | bloqueada: EV-02");
    finish_is_refused(&p);
}

#[track_caller]
fn plan_joins_what_each_case_waits_for() {
    let p = generated(PRINTS, &[SCRIPT, PLAIN]);
    decide(&p, &BLOCK);
    let both =
        "| - | TASK-01 | perguntar | falta testar: EV-03; bloqueada: EV-02 (sem o aparelho) |";
    has(&reviews(&p), both);
    let p = generated(PRINTS, &[SCRIPT, PLAIN]);
    decide(&p, &["--rejected", "EV-02", "--motivo", "conectou"]);
    let text = reviews(&p);
    has(&text, "| 1 | TASK-01 | corrigir | recusada: EV-02");
    has(&text, "falta testar: EV-03 |");
}

#[test]
fn ct14_wave_close_stops_for_the_untested_case() {
    let p = running(PRINTS, &[PLAIN]);
    let stdout = stops(&p, &CLOSE, STOP_USER);
    has(&stdout, "evidências a conferir: EV-02 (falta testar)");
    has(&stdout, "decisão do usuário em TASK-01");
    lacks(&stdout, "task finish");
}

#[test]
fn ct14_advance_stops_with_the_test_request() {
    let p = running(PRINTS, &[PLAIN]);
    ahead(&p);
    let stdout = stops(&p, &ADVANCE, STOP_USER);
    has(&stdout, "Parar: evidências: falta testar EV-02");
    let next = stdout.lines().find(|line| line.starts_with("Próximo:"));
    has(next.unwrap(), "vostok task manual SPEC-001 TASK-01");
    decide(&p, &BLOCK);
    let stdout = stops(&p, &ADVANCE, STOP_USER);
    has(&stdout, "Parar: evidências: bloqueada EV-02");
}

#[test]
fn ct14_coordinator_review_still_waits_for_the_user() {
    let p = running(MANUALS, &[PLAIN]);
    grant_to_coordinator(&p);
    ahead(&p);
    let stdout = stops(&p, &ADVANCE, STOP_USER);
    has(&stdout, "falta testar EV-02");
    lacks(&stdout, "--origem autonoma");
    let stdout = stops(&p, &["conduct", "run", SPEC], STOP_USER);
    has(
        &stdout,
        "pedir o teste com vostok task manual SPEC-001 TASK-01 (falta testar EV-02)",
    );
}

#[test]
fn ct14_refused_case_tells_how_to_test_again() {
    let p = running(PRINTS, &[PLAIN]);
    ahead(&p);
    decide(&p, &["--rejected", "EV-02", "--motivo", "não abriu"]);
    let stdout = stops(&p, &ADVANCE, 3);
    has(
        &stdout,
        "pedir ao usuário o novo teste (vostok task manual SPEC-001 TASK-01)",
    );
}

#[test]
fn ct14_old_manual_decided_again_waits_for_the_user() {
    let p = running(MANUALS, &[OLD]);
    put_photo(&p, "foto");
    grant_to_coordinator(&p);
    decide(&p, &["--rejected", "EV-02", "--motivo", "sem aviso"]);
    fix(&p, "novo\n");
    let (ok, stdout, stderr) = check(&p);
    assert!(ok, "{stdout}{stderr}");
    put_photo(&p, "foto nova");
    ahead(&p);
    let stdout = stops(&p, &ADVANCE, STOP_USER);
    has(&stdout, "EV-02");
    lacks(&stdout, "--origem autonoma");
}

#[test]
fn cb08_old_manual_with_file_follows_the_kind() {
    let p = running(PRINTS, &[OLD, PLAIN]);
    put_photo(&p, "foto");
    ahead(&p);
    let text = reviews(&p);
    has(&text, "EV-03 (falta testar)");
    lacks(&text, "EV-02");
    let p = running(PRINTS, &[OLD]);
    put_photo(&p, "foto");
    ahead(&p);
    has(&reviews(&p), "| TASK-01 | finalizar |");
    let p = running(MANUALS, &[OLD]);
    put_photo(&p, "foto");
    ahead(&p);
    let text = reviews(&p);
    has(&text, "| TASK-01 | awaiting_review | EV-02 |");
    lacks(&text, "falta testar");
}

#[test]
fn cb09_old_manual_without_file_is_to_test() {
    let p = generated(PRINTS, &[OLD]);
    has(&reviews(&p), "EV-02 (falta testar)");
    let accept = ["--reviewed", "EV-02", "--marcas", "1:ok"];
    decide(
        &p,
        &[accept.as_slice(), &["--motivo", "vi no aparelho"]].concat(),
    );
    let text = reviews(&p);
    lacks(&text, "falta testar");
    has(&text, "| TASK-01 | finalizar |");
}

/// Troca as datas e as durações, que mudam entre dois projetos iguais.
fn steady(text: &str) -> String {
    let digits = |c: char| if c.is_ascii_digit() { '0' } else { c };
    text.chars().map(digits).collect()
}

#[test]
fn ct14_task_without_manual_case_ignores_manual_files() {
    check_does_not_read_the_reviews();
    let outputs = [false, true].map(|with_files| {
        let p = running(PRINTS, &[]);
        if with_files {
            broken(&p, "x");
            let round = format!("{TASK_DIR}/evidencias/manual/x/rodadas/1/resultado.yml");
            write_file(&p, &round, "marks: 3\n");
        }
        let commands = [
            ["task", "check", SPEC, TASK].as_slice(),
            &["task", "reviews", SPEC],
            &CLOSE,
        ];
        let root = p.root().to_string_lossy().into_owned();
        commands.map(|args| {
            let output = p.vostok().args(args).output().unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            let stderr = String::from_utf8(output.stderr).unwrap();
            let text = format!("{stdout}{stderr}").replace(&root, "<raiz>");
            (output.status.code(), steady(&text))
        })
    });
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0][0].0, Some(0), "{:?}", outputs[0][0]);
}

#[track_caller]
fn check_does_not_read_the_reviews() {
    let p = running(PRINTS, &[]);
    let path = p.root().join(TASK_DIR).join("conferencias.md");
    std::fs::write(path, [0xff, 0xfe]).unwrap();
    let (ok, stdout, stderr) = check(&p);
    assert!(ok, "{stdout}{stderr}");
    assert!(task_file(&p, TASK, "conferencias.md").is_empty());
}
