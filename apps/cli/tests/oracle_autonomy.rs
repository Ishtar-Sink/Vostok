//! Aprovação gravada pela máquina sob o aval: quando nasce, quando deixa de valer e o que não a
//! repete (SPEC-110, RF-13, RN-05, RN-06, CB-07, CB-15).

mod aval;
mod common;
mod oracle_fixture;
mod quick_fixture;

use aval::conduct_grant;
use common::detail_fixture::{set_config, write_file};
use common::story_fixture::attach;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const CHANGED: &str = "EV-01 tela.png: mudou depois da aprovação da máquina";
const FINISH: [&str; 4] = ["task", "finish", SPEC, TASK];
const REVIEWS: [&str; 4] = ["task", "reviews", SPEC, TASK];
const EVIDENCE: [&str; 4] = ["task", "evidence", SPEC, TASK];
const FULL_HASH: usize = 64;
const DEPENDS: &str = "  - Depende: `valor.txt`\n";

fn change_trecho(project: &Project) {
    let path = format!("{}/verificacao.md", folder(TASK));
    replace_in(
        project,
        &path,
        "Trecho: `Spec cancelada`",
        "Trecho: `cancelada`",
    );
    let args = ["task", "adjust", "record", SPEC, TASK, "outro trecho"];
    expect(project, &args, 0);
}

/// O print aprovado pela máquina sob o aval.
fn approved() -> Project {
    let project = under_aval(PRINTS, COORDINATOR, &approved_print());
    ahead(&project, 0);
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
    project
}

#[test]
fn ct12_approved_print_is_recorded_by_the_machine() {
    let project = under_aval(PRINTS, COORDINATOR, &approved_print());
    let text = ahead(&project, 0);
    assert_has(&text, "EV-01 tela.png: aprovada pela máquina (estrutura).");
    assert_lacks(&text, "Evidências a conferir");
    let rows = rows(&project, TASK);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].id, "EV-01");
    assert_eq!(rows[0].mark, "conferida");
    assert_eq!(rows[0].origin, "oraculo");
    assert_eq!(rows[0].text, "aprovada pela máquina");
    assert_eq!(rows[0].hash.len(), FULL_HASH);
    assert_eq!(status(&project, TASK), "executed");
}

#[test]
fn rf26_story_aval_lets_the_machine_approve() {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    attach(&project, &[("STO-01", &[TASK])]);
    conduct_grant(&project, &format!("{SPEC}/STO-01"), "done");
    let text = ahead(&project, 0);
    assert_has(&text, "EV-01 tela.png: aprovada pela máquina (estrutura).");
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
}

#[test]
fn ct12_other_modes_wait_for_the_user() {
    let by_user = under_aval(PRINTS, USER, &approved_print());
    let without_aval = marked(PRINTS, COORDINATOR, &approved_print());
    for project in [by_user, without_aval] {
        ahead(&project, 0);
        assert_eq!(rows(&project, TASK), []);
        assert_eq!(status(&project, TASK), "awaiting_review");
    }
}

#[test]
fn cb07_changed_definition_ends_the_approval() {
    let project = approved();
    change_trecho(&project);
    let row = line_of(&expect(&project, &REVIEWS, 0), "| TASK-01 |");
    assert_eq!(row.split('|').nth(3).unwrap().trim(), "EV-01", "{row}");
    assert_has(&expect(&project, &FINISH, 1), CHANGED);
    let before = marks(&project, TASK).len();
    ahead(&project, 0);
    let marks = marks(&project, TASK);
    assert_eq!(marks[before..], ["retirada oraculo", "conferida oraculo"]);
}

#[test]
fn changed_content_or_companion_ends_the_approval() {
    let changes = [(IMAGE, "PNG2"), (GOOD_SCREEN, OTHER_TREE)];
    for (source, content) in changes {
        let project = under_aval(PRINTS, COORDINATOR, &approved_print());
        finalize_evidences(&project);
        assert_eq!(field(&project, TASK, "evidence_result"), "passed");
        write_file(&project, source, content);
        for (name, source) in [("tela.png", IMAGE), ("tela.estrutura.yml", GOOD_SCREEN)] {
            let bytes = std::fs::read_to_string(project.root().join(source)).unwrap();
            put_evidence(&project, TASK, name, &bytes);
        }
        assert_has(&expect(&project, &FINISH, 1), CHANGED);
        expect(&project, &EVIDENCE, 0);
        assert_eq!(
            marks(&project, TASK),
            ["conferida oraculo", "retirada oraculo", "conferida oraculo"],
            "{source}"
        );
    }
}

#[test]
fn expired_approval_does_not_return_without_aval() {
    let project = approved();
    revoke(&project);
    change_trecho(&project);
    ahead(&project, 0);
    let marks = marks(&project, TASK);
    assert_eq!(marks.last().unwrap(), "retirada oraculo", "{marks:?}");
    assert_eq!(status(&project, TASK), "awaiting_review");
}

#[test]
fn rn05_rejected_once_waits_for_the_user() {
    let project = approved();
    let reject = [
        "task",
        "evidence",
        SPEC,
        TASK,
        "--rejected",
        "EV-01",
        "--motivo",
        "cor errada",
    ];
    expect(&project, &reject, 0);
    for image in ["PNG2", "PNG3"] {
        write_file(&project, IMAGE, image);
        let text = ahead(&project, 0);
        assert_lacks(&text, "aprovada pela máquina");
        let marks = marks(&project, TASK);
        let machine = marks.iter().filter(|mark| *mark == "conferida oraculo");
        assert_eq!(machine.count(), 1, "só a de antes da recusa: {marks:?}");
        assert_eq!(status(&project, TASK), "awaiting_review");
        change_trecho_once(&project);
    }
}

/// O ajuste derruba conferências; a recusa antiga precisa continuar valendo depois dele.
fn change_trecho_once(project: &Project) {
    let text = std::fs::read_to_string(project.root().join(folder(TASK)).join("verificacao.md"));
    if text.unwrap().contains("Trecho: `Spec cancelada`") {
        change_trecho(project);
    }
}

#[test]
fn copied_evidence_does_not_carry_the_machine_approval() {
    let evidence = format!("{}{DEPENDS}", approved_print());
    let project = under_aval(PRINTS, COORDINATOR, &evidence);
    ahead(&project, 0);
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
    revoke(&project);
    add_task(&project, "TASK-02", true, &evidence);
    let text = ahead_of(&project, "TASK-02", 0);
    assert_has(&text, "reaproveitada de SPEC-001 TASK-01 EV-01");
    assert_eq!(rows(&project, "TASK-02"), []);
    assert_eq!(status(&project, "TASK-02"), "awaiting_review");
}

#[test]
fn cb15_quick_task_is_recorded_too() {
    let project = quick_fixture::quick_project("in_progress");
    set_config(&project, "evidence_review_kinds", PRINTS);
    write_file(&project, IMAGE, "PNG1");
    write_file(&project, GOOD_SCREEN, RIGHT_SCREEN);
    replace_in(
        &project,
        "vostok/config/autonomy.yml",
        "\nevidence_review: usuario\n",
        "\nevidence_review: coordenador\n",
    );
    let state = quick_fixture::state(&project);
    quick_fixture::write_quick(&project, "estado.yml", &format!("{state}oracle: 1\n"));
    let verification = quick_fixture::read_quick(&project, "verificacao.md");
    let (head, _) = verification.split_once("### Evidências").unwrap();
    let evidences = format!("{head}### Evidências\n\n{}", approved_print());
    quick_fixture::write_quick(&project, "verificacao.md", &evidences);
    conduct_grant(&project, "QT-001", "done");
    expect(&project, &["task", "check", "QT-001"], 0);
    expect(&project, &["task", "evidence", "QT-001", "--antecipada"], 0);
    let rows = rows_of(&quick_fixture::read_quick(&project, "conferencias.md"));
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].mark, "conferida");
    assert_eq!(rows[0].origin, "oraculo");
    assert_has(&quick_fixture::state(&project), "status: executed");
}
