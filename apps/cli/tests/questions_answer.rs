//! Testes do `vostok question answer` e do `vostok question enabled` (SPEC-105).

mod common;

use std::fs;

use common::questions::{decisions_file, questions_file, spec_project, write_round, ROUND_TWO};
use common::Project;

fn answered(project: &Project) -> String {
    fs::read_to_string(questions_file(project, "SPEC-001")).unwrap()
}

fn spec_with_round() -> Project {
    let project = spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    project
}

fn answer(project: &Project, scope: &str, id: &str, extra: &[&str]) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args(["question", "answer", scope, id]).args(extra);
    command
}

fn stdout(mut command: assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).unwrap()
}

fn stderr(mut command: assert_cmd::Command) -> String {
    let output = command.assert().failure().get_output().stderr.clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn answer_by_option_registers_chat_origin_and_the_decision() {
    let project = spec_with_round();
    answer(
        &project,
        "SPEC-001",
        "Q-01",
        &["--opcao", "B", "--comentario", "prefiro"],
    )
    .assert()
    .success();
    let file = answered(&project);
    for expected in [
        "origem: \"chat\"",
        "opcao: \"B\"",
        "comentario: \"prefiro\"",
    ] {
        assert!(file.contains(expected), "falta {expected}:\n{file}");
    }
    let date = file
        .lines()
        .find_map(|line| line.trim().strip_prefix("data: \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("a resposta tem data");
    assert!(
        date.len() == 20 && date.starts_with("20") && date.ends_with('Z'),
        "{date}"
    );
    let decisions = fs::read_to_string(decisions_file(&project, "SPEC-001")).unwrap();
    assert!(
        decisions.contains(
            "| resposta | Onde o formulário grava as respostas? → B: Navegador (comentário: prefiro) |"
        ),
        "{decisions}"
    );
    let signature = decisions.split("assinatura ").nth(1).unwrap();
    let hex: String = signature
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    assert_eq!(hex.len(), 12, "{decisions}");
}

#[test]
fn answer_recommended_records_the_recommended_option() {
    let project = spec_with_round();
    answer(&project, "SPEC-001", "Q-01", &["--recomendada"])
        .assert()
        .success();
    assert!(answered(&project).contains("opcao: \"A\""));
    let decisions = fs::read_to_string(decisions_file(&project, "SPEC-001")).unwrap();
    assert!(
        decisions.contains("A: Arquivo do harness (recomendada)"),
        "{decisions}"
    );
}

#[test]
fn answer_outro_with_text_records_the_text() {
    let project = spec_with_round();
    answer(&project, "SPEC-001", "Q-01", &["--outro", "Em memória"])
        .assert()
        .success();
    let file = answered(&project);
    assert!(
        file.contains("opcao: \"outro\"") && file.contains("texto: \"Em memória\""),
        "{file}"
    );
    let decisions = fs::read_to_string(decisions_file(&project, "SPEC-001")).unwrap();
    assert!(decisions.contains("Outro: Em memória"), "{decisions}");
}

#[test]
fn answer_outro_without_text_is_refused_and_writes_nothing() {
    let project = spec_with_round();
    let before = fs::read(questions_file(&project, "SPEC-001")).unwrap();
    for text in ["", "   "] {
        let err = stderr(answer(&project, "SPEC-001", "Q-01", &["--outro", text]));
        assert!(err.contains("Outro") && err.contains("texto"), "{err}");
    }
    assert_eq!(
        fs::read(questions_file(&project, "SPEC-001")).unwrap(),
        before
    );
    assert!(!decisions_file(&project, "SPEC-001").exists());
}

#[test]
fn answer_with_an_invalid_option_or_unknown_question_is_refused() {
    let project = spec_with_round();
    let before = fs::read(questions_file(&project, "SPEC-001")).unwrap();
    let cases: Vec<(&str, &str, Vec<&str>)> = vec![
        ("SPEC-001", "Q-01", vec!["--opcao", "Z"]),
        ("SPEC-001", "Q-01", vec!["--opcao", "C"]),
        ("SPEC-001", "Q-99", vec!["--opcao", "A"]),
        ("SPEC-099", "Q-01", vec!["--opcao", "A"]),
        ("SPEC-001", "Q-01", vec![]),
        ("SPEC-001", "Q-01", vec!["--opcao", "A", "--recomendada"]),
    ];
    for (scope, id, extra) in cases {
        let err = stderr(answer(&project, scope, id, &extra));
        assert!(!err.is_empty(), "{scope} {id} {extra:?}");
    }
    let err = stderr(answer(&project, "SPEC-001", "Q-01", &["--opcao", "C"]));
    assert!(err.contains("a opção C não existe na Q-01"), "{err}");
    let err = stderr(answer(&project, "SPEC-001", "Q-99", &["--opcao", "A"]));
    assert!(
        err.contains("a pergunta Q-99 não existe em SPEC-001"),
        "{err}"
    );
    assert_eq!(
        fs::read(questions_file(&project, "SPEC-001")).unwrap(),
        before
    );
    assert!(!decisions_file(&project, "SPEC-001").exists());
}

#[test]
fn answer_origin_painel_is_recorded_and_other_origin_is_refused() {
    let project = spec_with_round();
    answer(
        &project,
        "SPEC-001",
        "Q-01",
        &["--opcao", "A", "--origem", "painel"],
    )
    .assert()
    .success();
    assert!(answered(&project).contains("origem: \"painel\""));
    let before = answered(&project);
    answer(
        &project,
        "SPEC-001",
        "Q-02",
        &["--opcao", "A", "--origem", "web"],
    )
    .assert()
    .failure();
    assert_eq!(answered(&project), before);
}

#[test]
fn answer_new_reply_becomes_current_and_keeps_the_history() {
    let project = spec_with_round();
    answer(&project, "SPEC-001", "Q-01", &["--opcao", "A"])
        .assert()
        .success();
    let out = stdout(answer(&project, "SPEC-001", "Q-01", &["--opcao", "B"]));
    assert!(!out.contains("pergunta-repetida"), "{out}");
    let file = answered(&project);
    let first = file.find("opcao: \"A\"").expect("a primeira resposta fica");
    let second = file
        .find("opcao: \"B\"")
        .expect("a segunda resposta existe");
    assert!(first < second, "{file}");
    let decisions = fs::read_to_string(decisions_file(&project, "SPEC-001")).unwrap();
    let second_row = decisions.lines().find(|l| l.starts_with("| 2 |")).unwrap();
    assert!(second_row.contains("substitui 1"), "{decisions}");
}

#[test]
fn answer_in_a_project_reaches_the_listed_specs() {
    let project = Project::new();
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
    project
        .vostok()
        .args(["spec", "new", "Filha"])
        .assert()
        .success();
    let round = ROUND_TWO.replace(
        "    recomendada: A\n    porque: \"Sem o arquivo não há paridade com o chat.\"\n",
        "    recomendada: A\n    porque: \"Sem o arquivo não há paridade com o chat.\"\n    specs: [SPEC-001]\n",
    );
    write_round(&project, "PRJ-001", &round).success();
    answer(&project, "PRJ-001", "Q-01", &["--opcao", "A"])
        .assert()
        .success();
    let line = "Onde o formulário grava as respostas? → A: Arquivo do harness";
    for scope in ["PRJ-001", "SPEC-001"] {
        let decisions = fs::read_to_string(decisions_file(&project, scope)).unwrap();
        assert!(decisions.contains(line), "{scope}: {decisions}");
    }
    let out = stdout({
        let mut command = project.vostok();
        command.args([
            "decision",
            "answer",
            "SPEC-001",
            "--pergunta",
            "Onde o formulário grava as respostas?",
            "--resposta",
            "x",
        ]);
        command
    });
    assert!(out.contains("Já respondida"), "{out}");
}

fn enabled(project: &Project, skill: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["question", "enabled", skill])
        .assert()
}

#[test]
fn enabled_exits_0_for_refine_spec_and_1_for_adjust_spec() {
    let project = Project::new();
    enabled(&project, "refine-spec").success();
    let err = stderr({
        let mut command = project.vostok();
        command.args(["question", "enabled", "adjust-spec"]);
        command
    });
    assert!(
        err.contains("a skill adjust-spec não usa o arquivo de perguntas"),
        "{err}"
    );
}

#[test]
fn enabled_follows_the_configured_list() {
    let project = Project::new();
    let main = project.harness().join("config/main.yml");
    let text = fs::read_to_string(&main).unwrap();
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("skills:"))
        .unwrap();
    fs::write(&main, text.replace(line, "  skills: [adjust-spec]")).unwrap();
    enabled(&project, "adjust-spec").success();
    enabled(&project, "refine-spec").code(1);
}

#[test]
fn enabled_is_false_without_the_key() {
    let project = Project::new();
    let main = project.harness().join("config/main.yml");
    let text = fs::read_to_string(&main).unwrap();
    let start = text.find("questions:\n").unwrap();
    let rest = &text[start + "questions:\n".len()..];
    let end = rest.find("\n\n").map_or(rest.len(), |at| at + 1);
    fs::write(&main, format!("{}{}", &text[..start], &rest[end..])).unwrap();
    assert!(!fs::read_to_string(&main).unwrap().contains("questions:"));
    enabled(&project, "refine-spec").code(1);
}
