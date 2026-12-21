//! Testes do `vostok question write`: a rodada de perguntas gravada no arquivo do escopo (SPEC-105).

mod common;

use std::fs;

use common::questions::{questions_file, spec_project, write_round, ROUND_TWO};
use common::Project;

fn stdout(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).expect("stdout em UTF-8")
}

fn stderr(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).expect("stderr em UTF-8")
}

/// Rodada de uma pergunta com `extra` no fim dela e `options` no lugar das opções.
fn single(round: &str, options: &str, recommended: &str, extra: &str) -> String {
    format!(
        "rodada: {round}\nperguntas:\n  - titulo: \"Uma?\"\n    decide: \"Decidir.\"\n    opcoes:\n{options}    recomendada: {recommended}\n    porque: \"Porque sim.\"\n{extra}"
    )
}

const TWO_OPTIONS: &str = "      - { id: A, rotulo: \"Sim\", consequencia: \"Segue.\" }\n      - { id: B, rotulo: \"Não\", consequencia: \"Para.\" }\n";

#[test]
fn write_records_two_questions_with_stable_ids() {
    let project = spec_project();
    let out = stdout(write_round(&project, "SPEC-001", ROUND_TWO).success());
    assert!(out.contains("Q-01") && out.contains("Q-02"), "{out}");
    assert!(out.contains("work/perguntas/SPEC-001.yml"), "{out}");
    let file = fs::read_to_string(questions_file(&project, "SPEC-001")).unwrap();
    assert!(file.contains("id: \"Q-01\""), "{file}");
    assert!(file.contains("id: \"Q-02\""), "{file}");
    assert!(file.contains("escopo: \"SPEC-001\""), "{file}");
    assert!(file.contains("rodada: \"1\""), "{file}");
}

#[test]
fn write_refuses_a_question_without_porque_and_writes_nothing() {
    let project = spec_project();
    let broken = ROUND_TWO.replace("    porque: \"Equilibra foco e ritmo.\"\n", "");
    let err = stderr(write_round(&project, "SPEC-001", &broken).failure());
    assert!(
        err.contains("pergunta 2") && err.contains("porque"),
        "{err}"
    );
    assert!(!questions_file(&project, "SPEC-001").exists());
}

#[test]
fn write_refuses_each_invalid_required_field() {
    let three =
        format!("{TWO_OPTIONS}      - {{ id: C, rotulo: \"Talvez\", consequencia: \"Vê.\" }}\n");
    let six = ["A", "B", "C", "D", "E", "F"]
        .iter()
        .map(|id| format!("      - {{ id: {id}, rotulo: \"x\", consequencia: \"y\" }}\n"))
        .collect::<String>();
    let one = "      - { id: A, rotulo: \"Sim\", consequencia: \"Segue.\" }\n";
    let no_consequence = "      - { id: A, rotulo: \"Sim\" }\n      - { id: B, rotulo: \"Não\", consequencia: \"Para.\" }\n";
    let repeated = "      - { id: A, rotulo: \"Sim\", consequencia: \"Segue.\" }\n      - { id: A, rotulo: \"Não\", consequencia: \"Para.\" }\n";
    let out_of_range = "      - { id: A, rotulo: \"Sim\", consequencia: \"Segue.\" }\n      - { id: F, rotulo: \"Não\", consequencia: \"Para.\" }\n";
    let cases: Vec<(String, &str)> = vec![
        (
            single("1", &three, "A", "").replace("  - titulo: \"Uma?\"\n    decide", "  - decide"),
            "titulo",
        ),
        (
            single("1", &three, "A", "").replace("    decide: \"Decidir.\"\n", ""),
            "decide",
        ),
        (single("1", one, "A", ""), "opcoes"),
        (single("1", &six, "A", ""), "opcoes"),
        (single("1", no_consequence, "A", ""), "consequencia"),
        (single("1", repeated, "A", ""), "id"),
        (single("1", out_of_range, "A", ""), "id"),
        (single("1", TWO_OPTIONS, "C", ""), "recomendada"),
        (
            single("1", TWO_OPTIONS, "A", "").replace("    recomendada: A\n", ""),
            "recomendada",
        ),
        (single("zero", TWO_OPTIONS, "A", ""), "rodada"),
        (single("0", TWO_OPTIONS, "A", ""), "rodada"),
    ];
    for (yaml, field) in cases {
        let project = spec_project();
        let err = stderr(write_round(&project, "SPEC-001", &yaml).failure());
        assert!(err.contains(field), "esperava {field}: {err}\n{yaml}");
        assert!(!questions_file(&project, "SPEC-001").exists(), "{yaml}");
    }
}

#[test]
fn write_second_round_keeps_the_first_ids() {
    let project = spec_project();
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    let first = fs::read_to_string(questions_file(&project, "SPEC-001")).unwrap();
    let second = single("2", TWO_OPTIONS, "A", "");
    let out = stdout(write_round(&project, "SPEC-001", &second).success());
    assert!(out.contains("Q-03"), "{out}");
    let file = fs::read_to_string(questions_file(&project, "SPEC-001")).unwrap();
    assert!(file.contains("id: \"Q-03\""), "{file}");
    let kept = first.split("perguntas:").nth(1).unwrap().trim_end();
    assert!(file.contains(kept), "as perguntas antigas mudaram:\n{file}");
    for round in ["2", "1"] {
        let again = single(round, TWO_OPTIONS, "A", "");
        let err = stderr(write_round(&project, "SPEC-001", &again).failure());
        assert!(err.contains("rodada"), "{err}");
    }
}

#[test]
fn write_keeps_the_optional_fields() {
    let project = spec_project();
    let extra = "    hoje: \"Estado de hoje.\"\n    spec_preve: \"O que a spec prevê.\"\n    sugerido_em: \"docs/estudo.md\"\n    codigo: { antes: \"a: 1\", depois: \"a: 2\", linguagem: yaml }\n    exemplo: \"Um exemplo.\"\n    depende: { pergunta: Q-01, opcao: B }\n";
    write_round(&project, "SPEC-001", ROUND_TWO).success();
    write_round(&project, "SPEC-001", &single("2", TWO_OPTIONS, "A", extra)).success();
    let file = fs::read_to_string(questions_file(&project, "SPEC-001")).unwrap();
    for expected in [
        "hoje: \"Estado de hoje.\"",
        "spec_preve: \"O que a spec prevê.\"",
        "sugerido_em: \"docs/estudo.md\"",
        "antes: \"a: 1\"",
        "depois: \"a: 2\"",
        "linguagem: \"yaml\"",
        "exemplo: \"Um exemplo.\"",
        "pergunta: \"Q-01\"",
        "opcao: \"B\"",
    ] {
        assert!(file.contains(expected), "falta {expected}:\n{file}");
    }
}

#[test]
fn write_refuses_invalid_yaml_and_unknown_scope() {
    let project = spec_project();
    let err = stderr(write_round(&project, "SPEC-001", "rodada: 1\nsem dois pontos\n").failure());
    assert!(err.contains("linha"), "{err}");
    let err = stderr(write_round(&project, "SPEC-099", ROUND_TWO).failure());
    assert!(err.contains("spec SPEC-099 não encontrada"), "{err}");
    write_round(&project, "foo", ROUND_TWO).failure();
    let empty = stderr(write_round(&project, "SPEC-001", "").failure());
    assert!(empty.contains("entrada padrão"), "{empty}");
    assert!(!project.harness().join("work/perguntas").exists());
}

#[test]
fn write_accepts_specs_only_in_a_project_scope() {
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
    let with_specs = single("1", TWO_OPTIONS, "A", "    specs: [SPEC-001]\n");
    write_round(&project, "PRJ-001", &with_specs).success();
    let file = fs::read_to_string(questions_file(&project, "PRJ-001")).unwrap();
    assert!(file.contains("SPEC-001"), "{file}");

    let err = stderr(write_round(&project, "SPEC-001", &with_specs).failure());
    assert!(err.contains("specs"), "{err}");
    assert!(!questions_file(&project, "SPEC-001").exists());

    let missing = single("2", TWO_OPTIONS, "A", "    specs: [SPEC-099]\n");
    let err = stderr(write_round(&project, "PRJ-001", &missing).failure());
    assert!(err.contains("SPEC-099"), "{err}");
}
