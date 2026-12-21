//! Testes das perguntas herdadas do projeto e da pergunta repetida no `write` (SPEC-105).

mod common;

use std::fs;

use common::questions::{question_block, questions_file, round_of, write_round, ROUND_TWO};
use common::Project;

fn project_with_specs() -> Project {
    let project = Project::new();
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
    for title in ["Primeira", "Segunda"] {
        project
            .vostok()
            .args(["spec", "new", title])
            .assert()
            .success();
    }
    project
}

fn with_specs(block: String, specs: &str) -> String {
    format!("{block}    specs: [{specs}]\n")
}

fn project_round(specs: &str) -> String {
    let block = with_specs(question_block("Pergunta do projeto", ""), specs);
    round_of(1, &[block])
}

fn run(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn list(project: &Project, scope: &str, extra: &[&str]) -> String {
    run(project, &[&["question", "list", scope], extra].concat())
}

fn answer_option(project: &Project, scope: &str, id: &str) {
    run(project, &["question", "answer", scope, id, "--opcao", "A"]);
}

fn refused(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .args(args)
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    String::from_utf8(output).unwrap()
}

fn project_file(project: &Project) -> String {
    fs::read_to_string(questions_file(project, "PRJ-001")).unwrap()
}

#[test]
fn list_of_a_spec_shows_the_inherited_questions_after_its_own() {
    let project = project_with_specs();
    write_round(
        &project,
        "SPEC-001",
        &round_of(1, &[question_block("Própria", "")]),
    )
    .success();
    write_round(&project, "PRJ-001", &project_round("SPEC-001")).success();
    answer_option(&project, "PRJ-001", "Q-01");
    let out = list(&project, "SPEC-001", &[]);
    let own = out
        .find("Q-01 [pendente]")
        .unwrap_or_else(|| panic!("{out}"));
    let inherited = out
        .find("PRJ-001/Q-01 [respondida]")
        .unwrap_or_else(|| panic!("{out}"));
    assert!(own < inherited, "{out}");
    assert!(
        out.starts_with("SPEC-001: 1 perguntas, 1 pendentes (próxima: Q-01)"),
        "{out}"
    );
    let json: serde_json::Value =
        serde_json::from_str(&list(&project, "SPEC-001", &["--json"])).unwrap();
    assert_eq!(json["herdadas"][0]["id"], "PRJ-001/Q-01");
    assert_eq!(json["herdadas"][0]["estado"], "respondida");
    assert_eq!(json["total"], 1);
    assert_eq!(json["pendentes"], 1);
    assert_eq!(json["proxima"], "Q-01");
}

#[test]
fn inherited_state_is_computed_in_the_project_file() {
    let project = project_with_specs();
    let blocks = [
        with_specs(question_block("Origem", ""), "SPEC-001"),
        with_specs(
            question_block("Dependente", "{ pergunta: Q-01 }"),
            "SPEC-001",
        ),
    ];
    write_round(&project, "PRJ-001", &round_of(1, &blocks)).success();
    assert!(list(&project, "SPEC-001", &[]).contains("PRJ-001/Q-02 [bloqueada]"));
    answer_option(&project, "PRJ-001", "Q-01");
    assert!(list(&project, "SPEC-001", &[]).contains("PRJ-001/Q-02 [pendente]"));
}

#[test]
fn a_spec_outside_the_specs_list_inherits_nothing() {
    let project = project_with_specs();
    write_round(&project, "PRJ-001", &project_round("SPEC-001")).success();
    assert!(!list(&project, "SPEC-002", &[]).contains("PRJ-001/"));
    let json: serde_json::Value =
        serde_json::from_str(&list(&project, "SPEC-002", &["--json"])).unwrap();
    assert_eq!(json["herdadas"].as_array().unwrap().len(), 0);
}

#[test]
fn answer_from_a_spec_reaches_the_project_file_and_the_other_spec() {
    let project = project_with_specs();
    write_round(&project, "PRJ-001", &project_round("SPEC-001, SPEC-002")).success();
    answer_option(&project, "SPEC-001", "PRJ-001/Q-01");
    assert!(project_file(&project).contains("opcao: \"A\""));
    assert!(list(&project, "SPEC-002", &[]).contains("PRJ-001/Q-01 [respondida]"));
    assert!(list(&project, "PRJ-001", &[]).contains("Q-01 [respondida]"));
}

#[test]
fn show_accepts_the_inherited_id() {
    let project = project_with_specs();
    write_round(&project, "PRJ-001", &project_round("SPEC-001")).success();
    let out = run(&project, &["question", "show", "SPEC-001", "PRJ-001/Q-01"]);
    assert!(out.contains("## PRJ-001/Q-01"), "{out}");
    assert!(out.contains("Pergunta do projeto"), "{out}");
}

#[test]
fn inherited_id_of_a_spec_outside_specs_is_refused_and_writes_nothing() {
    let project = project_with_specs();
    write_round(&project, "PRJ-001", &project_round("SPEC-001")).success();
    let before = project_file(&project);
    let answer = [
        "question",
        "answer",
        "SPEC-002",
        "PRJ-001/Q-01",
        "--opcao",
        "A",
    ];
    let show = ["question", "show", "SPEC-002", "PRJ-001/Q-01"];
    for args in [&answer[..], &show[..]] {
        let message = refused(&project, args);
        assert!(
            message.contains("SPEC-002") && message.contains("specs"),
            "{message}"
        );
    }
    assert_eq!(project_file(&project), before);
    refused(&project, &["question", "show", "SPEC-001", "PRJ-009/Q-01"]);
}

fn answered_round_one() -> Project {
    let project = common::questions::spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    answer_option_b(&project);
    project
}

fn answer_option_b(project: &Project) {
    run(
        project,
        &["question", "answer", "SPEC-001", "Q-01", "--opcao", "B"],
    );
}

fn spec_file(project: &Project) -> String {
    fs::read_to_string(questions_file(project, "SPEC-001")).unwrap()
}

fn written(project: &Project, yaml: &str) -> String {
    let output = write_round(project, "SPEC-001", yaml)
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn write_warns_about_a_repeated_answered_question_and_does_not_create_it() {
    let project = answered_round_one();
    let repeated = question_block("  ONDE o formulário   grava as respostas? ", "");
    let yaml = round_of(2, &[repeated, question_block("Nova", "")]);
    let out = written(&project, &yaml);
    assert!(out.contains("Q-01") && out.contains("B"), "{out}");
    assert!(out.contains("não foi criada"), "{out}");
    assert!(out.contains("Q-03"), "{out}");
    assert_eq!(spec_file(&project).matches("id: \"Q-").count(), 3);
}

#[test]
fn write_maps_a_dependency_on_a_repeated_question_to_the_existing_id() {
    let project = answered_round_one();
    let blocks = [
        question_block("Onde o formulário grava as respostas?", ""),
        question_block("Nova um", ""),
        question_block("Nova dois", "{ pergunta: Q-03 }"),
        question_block("Nova três", "{ pergunta: Q-04 }"),
    ];
    written(&project, &round_of(2, &blocks));
    let file = spec_file(&project);
    assert_eq!(file.matches("id: \"Q-").count(), 5, "{file}");
    let section = |id: &str| {
        file.split(&format!("id: \"{id}\""))
            .nth(1)
            .unwrap()
            .to_string()
    };
    assert!(section("Q-04").contains("pergunta: \"Q-01\""), "{file}");
    assert!(section("Q-05").contains("pergunta: \"Q-03\""), "{file}");
    let out = list(&project, "SPEC-001", &[]);
    assert!(out.contains("Q-04 [pendente]"), "{out}");
    assert!(out.contains("Q-05 [bloqueada]"), "{out}");
}

#[test]
fn write_with_only_repeated_questions_leaves_the_file_unchanged() {
    let project = answered_round_one();
    let before = spec_file(&project);
    let yaml = round_of(
        2,
        &[question_block("Onde o formulário grava as respostas?", "")],
    );
    let out = written(&project, &yaml);
    assert!(out.contains("Q-01"), "{out}");
    assert_eq!(spec_file(&project), before);
}

#[test]
fn write_creates_a_question_with_the_same_title_when_the_first_has_no_answer() {
    let project = common::questions::spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    let yaml = round_of(
        2,
        &[question_block("Onde o formulário grava as respostas?", "")],
    );
    let out = written(&project, &yaml);
    assert!(out.contains("Q-03"), "{out}");
    assert_eq!(spec_file(&project).matches("id: \"Q-").count(), 3);
}
