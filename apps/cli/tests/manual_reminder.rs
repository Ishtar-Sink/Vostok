//! A tarefa já começada não volta por causa do teste de antes: o caso pede o motivo de ele não existir
//! (SPEC-135, RF-04, RF-05, CB-07).

mod common;
mod quick_fixture;

use common::closing::{self, approve, state, SPEC};
use common::detail_fixture::set_status;
use common::manual_fixture::{
    append, broken, has, lacks, replace, shown, written, PLAIN, SCRIPT, TASK, TASK_DIR,
};
use common::Project;
use quick_fixture::{assert_line, exits};

const REMINDER: &str = r#"Aviso: EV-03 protecao.png pede o teste de antes, mas a TASK-01 já começou e não volta. Pergunte ao usuário por que não há o antes e grave: vostok task manual SPEC-001 TASK-01 EV-03 --no-before "<motivo do usuário>". Se ele testou antes da mudança, use --before "A1:<marca>,A2:<marca>"."#;
const PENDING: &str =
    "Antes (a tarefa já começou sem este resultado; falta o motivo de não haver o antes):";
const RECORD: [&str; 6] = ["task", "adjust", "record", SPEC, TASK, "caso novo"];
const RECORD_MANUAL: [&str; 5] = ["task", "adjust", "record-manual", SPEC, TASK];

#[track_caller]
fn start(p: &Project, extra: &[&str]) -> String {
    let command = ["task", "start", SPEC, TASK];
    exits(p, &[&command[..], extra].concat(), 0).0
}

/// Tarefa em execução que ganhou depois um caso de antes e depois, a EV-03.
fn grown() -> Project {
    let p = written("[manual]", &[PLAIN]);
    closing::start(&p, TASK);
    append(&p, SCRIPT);
    p
}

#[test]
fn cb07_case_added_while_queued_asks_for_the_reason() {
    let p = written("[manual]", &[PLAIN]);
    approve(&p, TASK);
    start(&p, &["--fila"]);
    append(&p, SCRIPT);
    assert_line(&exits(&p, &RECORD, 0).0, REMINDER);
    exits(&p, &["task", "begin", SPEC, TASK], 0);
    has(&state(&p, TASK), "status: in_progress");
}

#[test]
fn cb07_case_added_while_running_asks_for_the_reason() {
    for adjust in [&RECORD[..], &RECORD_MANUAL] {
        let p = grown();
        let (stdout, _) = exits(&p, adjust, 0);
        assert_line(&stdout, REMINDER);
        assert_eq!(stdout.matches("já começou").count(), 1, "{stdout}");
        has(&state(&p, TASK), "status: in_progress");
        has(&shown(&p, &[]), PENDING);
        shown(&p, &["EV-03", "--no-before", "sem aparelho"]);
        replace(&p, "Abrir a tela.", "Abrir a tela inicial.");
        lacks(&exits(&p, adjust, 0).0, "já começou");
    }
}

#[test]
fn cb07_changed_script_while_running_reminds() {
    let p = written("[manual]", &[SCRIPT]);
    let before = ["EV-02", "--before", "A1:ok,A2:ok"];
    shown(&p, &before);
    closing::start(&p, TASK);
    replace(&p, "Tentar conectar a ferramenta.", "Conectar pelo cabo.");
    let (stdout, _) = exits(&p, &RECORD, 0);
    has(&stdout, "EV-02 protecao.png pede o teste de antes");
    shown(&p, &before);
}

#[test]
fn cb07_restart_reminds_and_does_not_stop() {
    let p = grown();
    set_status(&p, TASK, "approved");
    assert_line(&exits(&p, &RECORD, 0).0, REMINDER);
    let stdout = start(&p, &[]);
    has(&stdout, "recomeçada em execução");
    assert_line(&stdout, REMINDER);
    has(&state(&p, TASK), "status: in_progress");
}

#[test]
fn cb07_unreadable_progress_becomes_a_warning() {
    let p = grown();
    broken(&p, "protecao.png");
    let (stdout, _) = exits(&p, &RECORD, 0);
    let warning = stdout
        .lines()
        .find(|line| line.starts_with("Aviso: EV-03 protecao.png: "));
    has(warning.unwrap_or(&stdout), "andamento.yml ilegível");
    lacks(&stdout, "Pergunte ao usuário");
}

#[test]
fn cb07_unreadable_cases_do_not_fail_the_restart() {
    let p = grown();
    set_status(&p, TASK, "approved");
    exits(&p, &RECORD, 0);
    // o ajuste também lê este arquivo e recusaria antes do aviso
    let reviews = p.root().join(TASK_DIR).join("conferencias.md");
    std::fs::write(reviews, [0xff, 0xfe, b'\n']).unwrap();
    let stdout = start(&p, &[]);
    has(&stdout, "recomeçada em execução");
    has(
        &stdout,
        "Aviso: não foi possível conferir o teste de antes: ",
    );
    has(&state(&p, TASK), "status: in_progress");
}

#[test]
fn cb07_task_not_started_gets_no_reminder() {
    let p = written("[manual]", &[SCRIPT]);
    lacks(&exits(&p, &RECORD_MANUAL, 0).0, "já começou");
    has(&shown(&p, &[]), "Antes (falta registrar):");
}
