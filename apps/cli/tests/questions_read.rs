//! Testes de `question list`, `question show` e dos estados das perguntas (SPEC-105).

mod common;

use std::fs;

use common::questions::{
    many_questions, question_block, questions_file, round_of, spec_project, write_round,
};
use common::Project;

fn answer(project: &Project, id: &str, extra: &[&str]) {
    project
        .vostok()
        .args(["question", "answer", "SPEC-001", id])
        .args(extra)
        .assert()
        .success();
}

fn list(project: &Project, extra: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["question", "list", "SPEC-001"])
        .args(extra)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn refused(mut command: assert_cmd::Command) -> String {
    let output = command.assert().failure().get_output().stderr.clone();
    String::from_utf8(output).unwrap()
}

fn line_of<'a>(text: &'a str, id: &str) -> &'a str {
    text.lines()
        .find(|line| line.starts_with(&format!("{id} [")))
        .unwrap_or_else(|| panic!("falta a linha da {id}:\n{text}"))
}

fn plain(count: u32) -> Project {
    let project = spec_project();
    let blocks: Vec<String> = (1..=count)
        .map(|n| question_block(&format!("Pergunta {n}"), ""))
        .collect();
    write_round(&project, "SPEC-001", &round_of(1, &blocks)).success();
    project
}

fn dependent(depende: &str) -> Project {
    let project = spec_project();
    let blocks = [
        question_block("Origem", ""),
        question_block("Dependente", depende),
    ];
    write_round(&project, "SPEC-001", &round_of(1, &blocks)).success();
    project
}

fn answers(project: &Project) -> String {
    fs::read_to_string(questions_file(project, "SPEC-001")).unwrap()
}

#[test]
fn list_shows_states_and_the_next_question() {
    let project = plain(3);
    answer(&project, "Q-02", &["--opcao", "B"]);
    let out = list(&project, &[]);
    assert!(
        out.starts_with("SPEC-001: 3 perguntas, 2 pendentes (próxima: Q-01)"),
        "{out}"
    );
    assert!(line_of(&out, "Q-02").contains("[respondida]"), "{out}");
    assert!(line_of(&out, "Q-01").contains("[pendente]"), "{out}");
    assert!(line_of(&out, "Q-03").contains("[pendente]"), "{out}");
    answer(&project, "Q-01", &["--opcao", "A"]);
    assert!(list(&project, &[]).contains("(próxima: Q-03)"));
}

#[test]
fn list_json_has_the_same_content_as_the_text() {
    let project = plain(3);
    answer(&project, "Q-02", &["--opcao", "B"]);
    let text = list(&project, &[]);
    let json: serde_json::Value = serde_json::from_str(&list(&project, &["--json"])).unwrap();
    assert_eq!(json["escopo"], "SPEC-001");
    assert_eq!(json["pendentes"], 2);
    assert_eq!(json["proxima"], "Q-01");
    let items = json["perguntas"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    for item in items {
        let expected = format!(
            "{} [{}] {}",
            item["id"].as_str().unwrap(),
            item["estado"].as_str().unwrap(),
            item["titulo"].as_str().unwrap()
        );
        assert!(text.contains(&expected), "falta {expected}:\n{text}");
    }
    answer(&project, "Q-01", &["--opcao", "A"]);
    answer(&project, "Q-03", &["--opcao", "A"]);
    let done: serde_json::Value = serde_json::from_str(&list(&project, &["--json"])).unwrap();
    assert!(done["proxima"].is_null(), "{done}");
}

#[test]
fn list_of_a_scope_without_questions_prints_zero() {
    let project = spec_project();
    let out = list(&project, &[]);
    assert!(
        out.contains("SPEC-001: 0 perguntas, 0 pendentes (próxima: nenhuma)"),
        "{out}"
    );
    let mut missing = project.vostok();
    missing.args(["question", "list", "SPEC-099"]);
    assert!(refused(missing).contains("SPEC-099"));
}

#[test]
fn list_blocks_a_dependent_question_until_the_origin_is_answered() {
    let project = dependent("{ pergunta: Q-01, opcao: B }");
    let out = list(&project, &[]);
    let line = line_of(&out, "Q-02");
    assert!(line.contains("[bloqueada]"), "{out}");
    assert!(line.contains("espera a resposta da Q-01"), "{out}");
    assert!(out.contains("2 perguntas, 1 pendentes"), "{out}");
    answer(&project, "Q-01", &["--opcao", "B"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[pendente]"));
}

#[test]
fn list_marks_not_applicable_with_the_reason_and_leaves_the_pending() {
    let project = dependent("{ pergunta: Q-01, opcao: B }");
    answer(&project, "Q-01", &["--opcao", "A"]);
    let out = list(&project, &[]);
    let line = line_of(&out, "Q-02");
    assert!(line.contains("[nao_se_aplica]"), "{out}");
    assert!(
        line.contains("a Q-01 foi respondida com A, e esta pergunta só vale com B"),
        "{out}"
    );
    assert!(out.contains("0 pendentes (próxima: nenhuma)"), "{out}");
    let before = answers(&project);
    let mut command = project.vostok();
    command.args(["question", "answer", "SPEC-001", "Q-02", "--opcao", "A"]);
    assert!(refused(command).contains("não se aplica"));
    assert_eq!(answers(&project), before);
}

#[test]
fn answer_refuses_a_blocked_question_and_writes_nothing() {
    let project = dependent("{ pergunta: Q-01, opcao: B }");
    let before = answers(&project);
    let mut command = project.vostok();
    command.args(["question", "answer", "SPEC-001", "Q-02", "--opcao", "A"]);
    let message = refused(command);
    assert!(
        message.contains("bloqueada") && message.contains("Q-01"),
        "{message}"
    );
    assert_eq!(answers(&project), before);
}

#[test]
fn list_marks_review_and_keeps_the_previous_answer() {
    let project = dependent("{ pergunta: Q-01 }");
    answer(&project, "Q-01", &["--opcao", "B"]);
    answer(&project, "Q-02", &["--opcao", "A"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[respondida]"));
    answer(&project, "Q-01", &["--opcao", "C"]);
    let out = list(&project, &[]);
    let line = line_of(&out, "Q-02");
    assert!(line.contains("[rever]"), "{out}");
    assert!(line.contains("a Q-01 mudou de B para C"), "{out}");
    let second = answers(&project)
        .split("id: \"Q-02\"")
        .nth(1)
        .unwrap()
        .to_string();
    assert!(second.contains("opcao: \"A\""), "{second}");
    answer(&project, "Q-02", &["--opcao", "B"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[respondida]"));
}

#[test]
fn answer_with_the_same_origin_option_keeps_the_dependent_answered() {
    let project = dependent("{ pergunta: Q-01 }");
    answer(&project, "Q-01", &["--opcao", "B"]);
    answer(&project, "Q-02", &["--opcao", "A"]);
    answer(&project, "Q-01", &["--opcao", "B"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[respondida]"));
}

#[test]
fn dependent_with_option_returns_to_answered_when_the_origin_goes_back() {
    let project = dependent("{ pergunta: Q-01, opcao: B }");
    answer(&project, "Q-01", &["--opcao", "B"]);
    answer(&project, "Q-02", &["--opcao", "A"]);
    answer(&project, "Q-01", &["--opcao", "C"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[nao_se_aplica]"));
    answer(&project, "Q-01", &["--opcao", "B"]);
    assert!(line_of(&list(&project, &[]), "Q-02").contains("[respondida]"));
    assert!(answers(&project).contains("opcao: \"A\""));
}

fn full_question() -> String {
    question_block("Pergunta completa", "{ pergunta: Q-01, opcao: A }").replace(
        "    porque: \"Porque sim.\"\n",
        "    porque: \"Porque sim.\"\n    hoje: \"Hoje é assim.\"\n    spec_preve: \"A spec prevê isto.\"\n    sugerido_em: \"apps/cli/src/lib.rs\"\n    codigo:\n      antes: \"let a = 1;\"\n      depois: \"let a = 2;\"\n      linguagem: rust\n    exemplo: \"Um exemplo.\"\n",
    )
}

fn show(project: &Project, id: &str) -> String {
    let output = project
        .vostok()
        .args(["question", "show", "SPEC-001", id])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn show_prints_every_field_in_the_form_order() {
    let project = spec_project();
    let blocks = [question_block("Origem", ""), full_question()];
    write_round(&project, "SPEC-001", &round_of(1, &blocks)).success();
    answer(&project, "Q-01", &["--opcao", "A"]);
    answer(&project, "Q-02", &["--opcao", "B"]);
    let out = show(&project, "Q-02");
    let markers = [
        "## Q-02",
        "**Estado:**",
        "**Decide:**",
        "**Hoje:**",
        "**A spec prevê:**",
        "**Opções:**",
        "**Recomendada:**",
        "**Sugerido em:**",
        "**Código:**",
        "**Exemplo:**",
        "**Depende:**",
        "**Resposta vigente:**",
    ];
    let mut last = 0;
    for marker in markers {
        let at = out
            .find(marker)
            .unwrap_or_else(|| panic!("falta {marker}:\n{out}"));
        assert!(at >= last, "{marker} fora de ordem:\n{out}");
        last = at;
    }
    assert!(out.contains("- **A** A (recomendada): x."), "{out}");
    assert!(out.contains("- **B** B: x."), "{out}");
    assert!(out.contains("```rust\nlet a = 1;\n```"), "{out}");
    assert!(out.contains("```rust\nlet a = 2;\n```"), "{out}");
}

#[test]
fn show_omits_the_empty_optional_fields_and_shows_the_current_answer() {
    let project = plain(1);
    let out = show(&project, "Q-01");
    for absent in [
        "**Hoje:**",
        "**Código:**",
        "**Depende:**",
        "**Resposta vigente:**",
    ] {
        assert!(!out.contains(absent), "{absent} não devia sair:\n{out}");
    }
    answer(
        &project,
        "Q-01",
        &["--opcao", "B", "--comentario", "prefiro"],
    );
    let out = show(&project, "Q-01");
    let line = out
        .lines()
        .find(|line| line.starts_with("**Resposta vigente:** B"))
        .unwrap_or_else(|| panic!("falta a resposta vigente:\n{out}"));
    assert!(line.contains("prefiro") && line.contains("chat"), "{line}");
    assert!(out.contains("**Respostas anteriores:** 0"), "{out}");
}

#[test]
fn show_refuses_an_unknown_question() {
    let project = plain(1);
    let mut command = project.vostok();
    command.args(["question", "show", "SPEC-001", "Q-09"]);
    assert!(refused(command).contains("Q-09"));
}

#[test]
fn list_with_sixty_questions_stays_under_the_output_limit() {
    let project = spec_project();
    write_round(&project, "SPEC-001", &many_questions(60)).success();
    for number in 1..=10 {
        answer(&project, &format!("Q-{number:02}"), &["--opcao", "A"]);
    }
    for extra in [&[][..], &["--json"][..]] {
        let out = list(&project, extra);
        assert!(
            out.len() < vostok::output_budget::OUTPUT_LIMIT,
            "{} caracteres",
            out.len()
        );
    }
    assert!(list(&project, &[]).contains("60 perguntas, 50 pendentes"));
}
