//! Portões da condução: só a evidência que a máquina não decide para, e só a tarefa dela (SPEC-110,
//! RF-14, RF-16, CT-13).

mod aval;
mod common;
mod oracle_fixture;

use aval::{conduct_grant, git_init};
use common::detail_fixture::write_file;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const LOGS_AND_PRINTS: &str = "[automática, print]";
const OTHER: &str = "TASK-02";
const PHOTO: &str = "foto.pdf";
const WAITING: &str = "Parar: aguardando conferência do usuário:";

/// A outra tarefa, aprovada e livre, na onda dada.
fn add_free(project: &Project, wave: u32) {
    add_task(project, OTHER, true, &text());
    set_status(project, OTHER, "approved");
    set_wave(project, OTHER, wave);
}

fn finish_and_commit(project: &Project, id: &str) {
    set_status(project, id, "done");
    git_init(project);
}

/// A TASK-02 anda antes, e só depois dela a condução para pela TASK-01.
#[track_caller]
fn free_goes_first(project: &Project, wave: u32, waiting: &str) {
    let execute = format!("Próximo: execute-task {SPEC} onda {wave}");
    assert_next(project, SPEC, &execute);
    finish_and_commit(project, OTHER);
    assert_next(project, SPEC, &format!("{WAITING} TASK-01 ({waiting})"));
}

#[test]
fn ct13_free_task_goes_before_the_video() {
    let project = under_aval(PRINTS, COORDINATOR, &video());
    ahead(&project, 0);
    assert_eq!(status(&project, TASK), "awaiting_review");
    add_free(&project, 1);
    free_goes_first(&project, 1, "EV-01, vídeo");
}

#[test]
fn ct13_free_task_in_the_next_wave_goes_too() {
    let project = under_aval(PRINTS, COORDINATOR, &video());
    ahead(&project, 0);
    set_pending_validation(&project, TASK);
    add_free(&project, 2);
    free_goes_first(&project, 2, "EV-01, vídeo");
}

#[test]
fn manual_with_usuario_stops_like_the_video() {
    for validating in [false, true] {
        let project = under_aval(PRINTS, USER, &manual(PHOTO));
        put_evidence(&project, TASK, PHOTO, "foto");
        ahead(&project, 0);
        assert_eq!(status(&project, TASK), "awaiting_review");
        if validating {
            set_pending_validation(&project, TASK);
        }
        add_free(&project, 1);
        free_goes_first(&project, 1, "EV-01, manual");
    }
}

#[test]
fn each_reason_is_named() {
    let human = "- `saida-final.txt` (automática): `cat saida.txt`\n  - Título: A saída\n  - Prova: a saída aparece.\n  - Oráculo: humano\n  - Trecho: `soma pronta`\n";
    let evidences = [
        video(),
        manual(PHOTO),
        manual("falta.pdf"),
        print("nua", None),
        human.to_string(),
        approved_print(),
    ]
    .concat();
    let project = under_aval(LOGS_AND_PRINTS, COORDINATOR, &evidences);
    put_evidence(&project, TASK, PHOTO, "foto");
    ahead(&project, 0);
    let reject = [
        "task",
        "evidence",
        SPEC,
        TASK,
        "--rejected",
        "EV-06",
        "--motivo",
        "cor errada",
    ];
    expect(&project, &reject, 0);
    write_file(&project, IMAGE, "PNG2");
    ahead(&project, 0);
    let reasons = "EV-01, vídeo; EV-02, manual; EV-03, manual sem arquivo; EV-04, print sem acompanhante; EV-05, Oráculo: humano; EV-06, recusada antes pelo usuário";
    assert_next(&project, SPEC, &format!("{WAITING} TASK-01 ({reasons})"));

    let both = format!("{}{}", approved_print(), text());
    let project = under_aval(LOGS_AND_PRINTS, USER, &both);
    ahead(&project, 0);
    let expected = format!("{WAITING} TASK-01 (EV-01, print; EV-02, texto)");
    assert_next(&project, SPEC, &expected);
}

#[test]
fn task_aval_stops_with_the_reason() {
    let project = marked(PRINTS, COORDINATOR, &video());
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    ahead(&project, 0);
    let reason = "Parar: a TASK-01 espera a conferência das evidências pelo usuário: EV-01, vídeo";
    assert_next(&project, "SPEC-001/TASK-01", reason);
    set_pending_validation(&project, TASK);
    assert_next(&project, "SPEC-001/TASK-01", reason);
}

#[test]
fn missing_file_does_not_wait_for_the_user() {
    let project = under_aval(LOGS_AND_PRINTS, USER, &text());
    ahead(&project, 0);
    assert_eq!(status(&project, TASK), "awaiting_review");
    let log = format!("{}/evidencias/log.txt", folder(TASK));
    std::fs::remove_file(project.root().join(log)).unwrap();
    assert_next(&project, SPEC, "Próximo: finish-task SPEC-001 TASK-01");
}

#[test]
fn free_task_awaiting_the_machine_goes_past_the_earlier_wave() {
    let project = marked(PRINTS, COORDINATOR, &video());
    add_task(&project, OTHER, true, &approved_print());
    set_wave(&project, OTHER, 2);
    for id in [TASK, OTHER] {
        ahead_of(&project, id, 0);
        assert_eq!(status(&project, id), "awaiting_review");
    }
    grant(&project);
    assert_next(&project, SPEC, "Próximo: finish-task SPEC-001 TASK-02");
}
