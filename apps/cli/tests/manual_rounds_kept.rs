//! O teste do usuário não se perde nem deixa concluir a tarefa quando a volta para no meio ou o roteiro
//! muda depois da recusa (SPEC-135, RF-15, RF-16, CT-15).

mod common;

use std::fs;

use common::closing::SPEC;
use common::detail_fixture::{run, task_file, write_file};
use common::manual_fixture::*;
use common::Project;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_progress::Origin;

const ACCEPT: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"];

/// Tarefa em validação com o resultado das evidências já aceito e um anexo no caso.
fn accepted_in_validation() -> Project {
    let p = running("[manual]", &[SCRIPT]);
    attach(&case(&p, "protecao.png"), "foto.png", b"um", Origin::User);
    ahead(&p);
    decide(&p, &ACCEPT);
    ahead(&p);
    let state = task_file(&p, TASK, "estado.yml");
    let validating = state.replace("status: executed", "status: validating");
    write_file(&p, &format!("{TASK_DIR}/estado.yml"), &validating);
    assert_eq!(field(&p, "evidence_result"), "passed");
    p
}

/// O `task finish` recusa por causa das evidências.
#[track_caller]
fn not_finished(p: &Project) {
    let (ok, stdout, stderr) = run(p, &["task", "finish", SPEC, TASK]);
    assert!(!ok, "{stdout}");
    has(&format!("{stdout}{stderr}"), "evidence_result");
}

const RETEST: [&str; 3] = ["EV-02", "--retest", "trocou o aparelho"];

#[test]
fn ct15_retest_stopped_at_the_move_does_not_finish_the_task() {
    let p = accepted_in_validation();
    // Um arquivo no lugar da pasta impede a mudança do anexo.
    let blocked = inside(&p, "protecao.png", "rodadas/1/depois");
    fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    fs::write(&blocked, "").unwrap();
    let (code, stdout, _) = manual(&p, &RETEST);
    assert_ne!(code, 0, "{stdout}");
    assert_eq!(state(&p, "EV-02"), "retirada");
    assert_eq!(field(&p, "evidence_result"), "pending");
    not_finished(&p);
    fs::remove_file(&blocked).unwrap();
    checked(&p);
    assert!(inside(&p, "protecao.png", "rodadas/1/depois/01-foto.png").is_file());
}

#[test]
fn ct15_retest_stopped_before_the_withdrawal_can_be_repeated() {
    let p = accepted_in_validation();
    let path = format!("{TASK_DIR}/conferencias.md");
    let accepted = task_file(&p, TASK, "conferencias.md");
    shown(&p, &RETEST);
    // O disco de uma queda depois da rodada guardada: a última linha ainda é o aceite.
    write_file(&p, &path, &accepted);
    not_finished(&p);
    has(&shown(&p, &RETEST), "(rodada 1 guardada)");
    assert_eq!(state(&p, "EV-02"), "retirada");
    assert!(round(&p, "protecao.png", 2).is_empty());
}

/// Caso recusado com anexo, nota e `Antes:` marcado, cujo roteiro mudou depois.
fn refused_with_a_new_script() -> Project {
    let p = running("[manual]", &[SCRIPT]);
    attach(&case(&p, "protecao.png"), "foto.png", b"um", Origin::User);
    shown(&p, &["EV-02", "--before", "A1:ok,A2:ok"]);
    note(&p, "1", "a tela piscou");
    let marks = "A1:falhou,1:falhou";
    decide(
        &p,
        &[
            "--rejected",
            "EV-02",
            "--motivo",
            "conectou",
            "--marcas",
            marks,
        ],
    );
    replace(&p, "Tentar conectar", "Conectar pelo cabo");
    p
}

#[test]
fn ct15_new_test_after_a_new_script_stays_out_of_the_old_round() {
    let p = refused_with_a_new_script();
    let path = file(&p, "nova.png", b"dois");
    shown(&p, &["EV-02", "--attach", path.to_str().unwrap()]);
    assert_eq!(state(&p, "EV-02"), "retirada");
    corrected(&p);
    let kept = round(&p, "protecao.png", 1);
    has(&kept, "foto.png");
    lacks(&kept, "nova.png");
    has(&kept, "a tela piscou");
    let progress = case(&p, "protecao.png").load().unwrap().progress;
    assert_eq!(progress.attachments.len(), 1);
    has(&progress.attachments[0].file, "nova.png");
    assert!(round(&p, "protecao.png", 2).is_empty());
}

#[test]
fn ct15_before_of_another_script_is_not_kept() {
    let p = refused_with_a_new_script();
    corrected(&p);
    let kept = round(&p, "protecao.png", 1);
    for part in ["A1:falhou", "A1:ok A2:ok", "a tela piscou"] {
        has(&kept, part);
    }
    let progress = case(&p, "protecao.png").load().unwrap().progress;
    assert_eq!(progress.before.marks, Marks::default());
}
