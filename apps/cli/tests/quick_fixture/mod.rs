//! Projeto com a avulsa `QT-001` montada à mão, usado pela condução e pelo commit (SPEC-108, TASK-04).

#![allow(dead_code)]

use std::process::Command;

use crate::common::advancing::{criteria, ok, verification, PASSING, RECORD, TESTS_PROOF};
use crate::common::detail_fixture::{set_config, write_file};
use crate::common::Project;

const QUICK_DIR: &str = "vostok/work/tasks/QT-001";
const EXECUTION: &str = "### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Faça.\n";
const CONCLUSION: &str = "Texto da conclusão.\n";
pub const DELIVERY: &str = "Entrega a parte.";
/// Data do commit inicial, bem antes da conclusão: o plano de commit compara as duas em segundos.
const FIRST_COMMIT_DATE: &str = "2026-01-01T00:00:00Z";
const GIT_IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@t"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@t"),
];

/// A opção que o `green` exige; vazio nos outros subcomandos.
pub fn delivery_args(verb: &str) -> &'static [&'static str] {
    if verb == "green" {
        &["--delivery", DELIVERY]
    } else {
        &[]
    }
}

pub fn write_quick(project: &Project, name: &str, text: &str) {
    write_file(project, &format!("{QUICK_DIR}/{name}"), text);
}

pub fn read_quick(project: &Project, name: &str) -> String {
    std::fs::read_to_string(project.root().join(QUICK_DIR).join(name)).unwrap()
}

pub fn quick_project(status: &str) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    write_file(&project, "a.txt", "um\n");
    let state = format!("id: QT-001\nkind: quick\ntitle: \"Avulsa\"\nstatus: {status}\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n");
    for (name, text) in [
        ("estado.yml", state),
        ("execucao.md", EXECUTION.to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_quick(&project, name, &text);
    }
    project
}

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
pub fn run(project: &Project, args: &[&str], stdin: &str) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(args)
        .envs(GIT_IDENTITY)
        .write_stdin(stdin)
        .output()
        .unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

/// Exige o código e devolve a saída padrão e a de erro.
#[track_caller]
pub fn exits(project: &Project, args: &[&str], expected: i32) -> (String, String) {
    let (code, stdout, stderr) = run(project, args, "");
    assert_eq!(code, expected, "{args:?}\n{stdout}\n{stderr}");
    (stdout, stderr)
}

#[track_caller]
pub fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
pub fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

pub fn state(project: &Project) -> String {
    read_quick(project, "estado.yml")
}

/// Troca só a linha `status:`, sem tocar no bloco do aval.
pub fn set_status(project: &Project, status: &str) {
    let lines: Vec<String> = state(project)
        .lines()
        .map(|line| match line.starts_with("status: ") {
            true => format!("status: {status}"),
            false => line.to_string(),
        })
        .collect();
    write_quick(project, "estado.yml", &format!("{}\n", lines.join("\n")));
}

pub fn approve_by_hand(project: &Project) {
    ok(project, &["task", "adjust", "record-manual", "QT-001"]);
    let text = state(project);
    let hash = text
        .lines()
        .find_map(|line| line.strip_prefix("content_hash:"))
        .expect("content_hash no estado")
        .trim()
        .to_string();
    let approved = text.replace("status: pending", "status: approved");
    let approved = approved.trim_end();
    write_quick(
        project,
        "estado.yml",
        &format!("approved_hash: {hash}\n{approved}\n"),
    );
}

fn commit_in_the_past(project: &Project) {
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["-c", "commit.gpgsign=false", "commit", "-qm", "x"],
    ] {
        let status = Command::new("git")
            .args(args)
            .envs(GIT_IDENTITY)
            .env("GIT_AUTHOR_DATE", FIRST_COMMIT_DATE)
            .env("GIT_COMMITTER_DATE", FIRST_COMMIT_DATE)
            .current_dir(project.root())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

/// Da avulsa pendente à conferida: aprovada, iniciada, com `a.txt` mudado e as provas geradas.
pub fn verify_quick(project: &Project) {
    commit_in_the_past(project);
    ok(project, &["commit", "check"]);
    approve_by_hand(project);
    ok(project, &["task", "start", "QT-001"]);
    write_file(project, "a.txt", "dois\n");
    for step in ["tests", "regression", "evidence"] {
        ok(project, &["task", step, "QT-001"]);
    }
    ok(project, &["task", "mark-criteria", "QT-001", "1"]);
    write_quick(project, "executivo.md", CONCLUSION);
    write_quick(project, "tecnico.md", CONCLUSION);
}

pub fn finish_quick(project: &Project) {
    verify_quick(project);
    ok(project, &["task", "finish", "QT-001"]);
}
