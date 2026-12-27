//! Testes da pasta das perguntas no `vostok update` (SPEC-133, CT-01 a CT-03, CB-01, CB-02).

mod common;

use std::fs;

use common::questions::{question_block, questions_file, round_of, write_round};
use common::Project;
use tempfile::TempDir;

const REMOVED_QUESTIONS: &str = "Pasta removida: vostok/work/perguntas\n";
const OLD_QUESTION: &str = "vostok/work/perguntas/aberta/PER-001.md";

fn installed() -> Project {
    let project = Project {
        dir: TempDir::new().expect("criar pasta temporária"),
    };
    run(&project, &["init", "--yes", "--tools", "codex"]);
    project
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
    String::from_utf8(output).expect("UTF-8")
}

fn write(project: &Project, relative: &str) {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().expect("pasta pai")).expect("criar pasta");
    fs::write(path, "x\n").expect("gravar arquivo");
}

/// Uma rodada atual com a Q-01 respondida e a Q-02 pendente.
fn with_current_round() -> Project {
    let project = installed();
    run(&project, &["spec", "new", "Teste"]);
    let round = round_of(
        1,
        &[
            question_block("Primeira", ""),
            question_block("Segunda", ""),
        ],
    );
    write_round(&project, "SPEC-001", &round).success();
    run(
        &project,
        &["question", "answer", "SPEC-001", "Q-01", "--opcao", "A"],
    );
    project
}

fn assert_shows(out: &str, expected: &[&str]) {
    for text in expected {
        assert!(out.contains(text), "faltou {text:?} em:\n{out}");
    }
}

#[test]
fn ct01_cb02_update_keeps_the_current_round() {
    let project = with_current_round();
    let file = questions_file(&project, "SPEC-001");
    let before = fs::read(&file).expect("ler a rodada");

    let out = run(&project, &["update"]);

    assert!(!out.contains(REMOVED_QUESTIONS), "{out}");
    assert_eq!(fs::read(&file).expect("ler a rodada"), before);
    assert_shows(
        &run(&project, &["question", "list", "SPEC-001"]),
        &[
            "SPEC-001: 2 perguntas, 1 pendentes (próxima: Q-02)",
            "Q-01 [respondida] Primeira | resposta: A",
            "Q-02 [pendente] Segunda",
        ],
    );
    assert_shows(
        &run(&project, &["question", "show", "SPEC-001", "Q-02"]),
        &["**Estado:** pendente", "- **A**", "- **B**", "- **C**"],
    );
}

#[test]
fn ct02_cb01_update_keeps_the_folder_with_both_formats() {
    let project = with_current_round();
    write(&project, OLD_QUESTION);
    write(&project, "vostok/work/pedidos/pendente/PED-001.md");
    write(&project, "vostok/work/avais/SPEC-001.log");

    let out = run(&project, &["update"]);

    assert!(!out.contains(REMOVED_QUESTIONS), "{out}");
    assert!(questions_file(&project, "SPEC-001").exists());
    assert!(project.root().join(OLD_QUESTION).exists());
    for folder in ["vostok/work/pedidos", "vostok/work/avais"] {
        assert!(!project.root().join(folder).exists(), "{folder}");
        assert_shows(&out, &[&format!("Pasta removida: {folder}\n")]);
    }
}

#[test]
fn ct03_update_removes_the_folder_with_only_the_old_format() {
    let project = installed();
    write(&project, OLD_QUESTION);

    let out = run(&project, &["update"]);

    assert!(!project.root().join("vostok/work/perguntas").exists());
    assert_shows(&out, &[REMOVED_QUESTIONS]);
}
