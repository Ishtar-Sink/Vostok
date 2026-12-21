//! Testes da validação da dependência no `question write` (SPEC-105).

mod common;

use common::questions::{question_block, questions_file, round_of, spec_project, write_round};
use common::Project;

fn refused(project: &Project, yaml: &str) -> String {
    let output = write_round(project, "SPEC-001", yaml)
        .failure()
        .get_output()
        .stderr
        .clone();
    String::from_utf8(output).unwrap()
}

fn nothing_written(project: &Project) {
    assert!(!questions_file(project, "SPEC-001").exists());
}

#[test]
fn write_refuses_a_dependency_on_a_missing_question() {
    let project = spec_project();
    let yaml = round_of(1, &[question_block("Primeira", "{ pergunta: Q-09 }")]);
    let message = refused(&project, &yaml);
    assert!(
        message.contains("Q-09") && message.contains("não existe"),
        "{message}"
    );
    nothing_written(&project);
}

#[test]
fn write_refuses_a_dependency_on_a_missing_option() {
    let project = spec_project();
    let blocks = [
        question_block("Origem", ""),
        question_block("Dependente", "{ pergunta: Q-01, opcao: E }"),
    ];
    let message = refused(&project, &round_of(1, &blocks));
    assert!(
        message.contains("opção E") && message.contains("A, B, C"),
        "{message}"
    );
    nothing_written(&project);
}

#[test]
fn write_refuses_a_dependency_cycle_and_a_self_dependency() {
    let project = spec_project();
    let blocks = [
        question_block("Primeira", "{ pergunta: Q-02 }"),
        question_block("Segunda", "{ pergunta: Q-01 }"),
    ];
    let message = refused(&project, &round_of(1, &blocks));
    assert!(
        message.contains("ciclo") && message.contains("Q-01 -> Q-02 -> Q-01"),
        "{message}"
    );
    nothing_written(&project);
    let own = round_of(1, &[question_block("Sozinha", "{ pergunta: Q-01 }")]);
    assert!(refused(&project, &own).contains("ciclo"));
    nothing_written(&project);
}

#[test]
fn write_accepts_a_dependency_on_a_question_of_an_earlier_round() {
    let project = spec_project();
    write_round(
        &project,
        "SPEC-001",
        &round_of(1, &[question_block("Primeira", "")]),
    )
    .success();
    let later = round_of(2, &[question_block("Segunda", "{ pergunta: Q-01 }")]);
    write_round(&project, "SPEC-001", &later).success();
    let out = project
        .vostok()
        .args(["question", "list", "SPEC-001"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("Q-02 [bloqueada]"), "{out}");
    let same = round_of(
        3,
        &[
            question_block("Terceira", ""),
            question_block("Quarta", "{ pergunta: Q-03 }"),
        ],
    );
    write_round(&project, "SPEC-001", &same).success();
}
