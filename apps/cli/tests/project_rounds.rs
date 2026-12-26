//! Onda digitada mantida na decomposição e perguntas do projeto (SPEC-113, RF-13, RF-14, RF-15).

mod common;

use std::fs;

use common::approval::version_in;
use common::finalize_light::{passes, read, run};
use common::questions::{question_block, round_of, write_round};
use common::Project;
use vostok::commands::project;
use vostok::commands::shown_version::version_of;
use vostok::harness::Harness;

const DECOMPOSITION: &str = "vostok/work/projects/PRJ-001/decomposicao.md";
const BRIEF: &str = "vostok/work/projects/PRJ-001/projeto.md";
const EMPTY_SPEC: &str = "| - | - | - | - | - | - | - | - | - |";
const EMPTY_QUESTION: &str = "| - | - | - | - |";
const MARK_PROPOSED: [&str; 3] = ["project", "mark-proposed", "PRJ-001"];
const REFINE_ROUND: [&str; 4] = ["project", "round", "PRJ-001", "refine"];
const WRONG_WAVES: [(&str, &str, &str); 3] = [
    ("P-01", "-", "3"),
    ("P-02", "P-01", "1"),
    ("P-03", "P-02", "1"),
];

fn replace(project: &Project, file: &str, from: &str, to: &str) {
    let content = read(project, file);
    assert!(content.contains(from), "falta {from:?} em:\n{content}");
    fs::write(project.root().join(file), content.replacen(from, to, 1)).expect("gravar o arquivo");
}

/// Projeto com as specs propostas dadas por (ID, "Depende de", "Onda").
fn project_with(rows: &[(&str, &str, &str)]) -> Project {
    let project = Project::new();
    passes(&project, &["project", "new", "Loja"]);
    if rows.is_empty() {
        return project;
    }
    replace(&project, BRIEF, "| - | - |", "| RP-01 | Requisito |");
    let lines: Vec<String> = rows
        .iter()
        .map(|(id, depends, wave)| {
            format!(
                "| {id} | Spec {id} | feature | objetivo | fronteira | RP-01 | {depends} | {wave} | - |"
            )
        })
        .collect();
    replace(&project, DECOMPOSITION, EMPTY_SPEC, &lines.join("\n"));
    project
}

fn state(project: &Project) -> project::ProjectState {
    let harness = Harness::locate(project.root()).expect("achar o harness");
    project::ProjectState::load(&harness, "PRJ-001").expect("ler o estado")
}

#[track_caller]
fn assert_kept(project: &Project, stdout: &str, rows: [&str; 3]) {
    let content = read(project, DECOMPOSITION);
    for line in content.lines().filter(|line| line.starts_with("| P-")) {
        println!("decomposicao.md: {line}");
    }
    for row in rows {
        assert!(content.contains(row), "falta {row:?} em:\n{content}");
    }
    assert_eq!(version_in(stdout), version_of(content.as_bytes()));
    let harness = Harness::locate(project.root()).expect("achar o harness");
    let hash = project::decomposition_hash(&harness, "PRJ-001").expect("calcular o hash");
    assert_eq!(state(project).decomposition_hash, Some(hash));
}

/// O `project plan` avisa cada spec cuja onda digitada diverge da calculada.
#[track_caller]
fn assert_warns(project: &Project, waves: &[(&str, u32, u32)]) {
    let stdout = passes(project, &["project", "plan", "PRJ-001"]);
    for (id, typed, computed) in waves {
        let warning = format!(
            "Aviso: {id} está na onda {typed} em decomposicao.md; a ordem calculada é {computed}."
        );
        assert!(stdout.contains(&warning), "falta {warning:?} em:\n{stdout}");
    }
}

#[test]
fn ct14_mark_proposed_keeps_the_typed_wave() {
    let project = project_with(&WRONG_WAVES);
    let stdout = passes(&project, &MARK_PROPOSED);
    assert_kept(
        &project,
        &stdout,
        ["| - | 3 | - |", "| P-01 | 1 | - |", "| P-02 | 1 | - |"],
    );
    assert_warns(&project, &[("P-01", 3, 1), ("P-02", 1, 2), ("P-03", 1, 3)]);
}

#[test]
fn ct14_adjust_record_keeps_the_typed_wave() {
    let project = project_with(&WRONG_WAVES);
    passes(&project, &MARK_PROPOSED);
    replace(
        &project,
        DECOMPOSITION,
        "| P-01 | 1 | - |",
        "| P-01 | 9 | - |",
    );
    let stdout = passes(
        &project,
        &[
            "project",
            "adjust",
            "record",
            "PRJ-001",
            "P-02: onda revista",
        ],
    );
    assert_kept(
        &project,
        &stdout,
        ["| - | 3 | - |", "| P-01 | 9 | - |", "| P-02 | 1 | - |"],
    );
    assert_warns(&project, &[("P-02", 9, 2)]);
}

#[test]
fn ct15_mark_proposed_refuses_an_open_question() {
    let project = project_with(&[("P-01", "-", "7")]);
    replace(
        &project,
        DECOMPOSITION,
        EMPTY_QUESTION,
        "| 1 | Qual banco? | P-01 | aberta |\n| 2 | Qual fila? | P-01 | respondida |\n| 3 | Qual cache? | P-01 | aberta |",
    );
    let before = read(&project, DECOMPOSITION);
    let (code, _, stderr) = run(&project, &MARK_PROPOSED);
    assert_eq!(code, 1);
    assert!(stderr.contains("- 1: Qual banco?"), "{stderr}");
    assert!(stderr.contains("- 3: Qual cache?"), "{stderr}");
    assert!(!stderr.contains("Qual fila?"), "{stderr}");
    let state = state(&project);
    assert_eq!(state.status, "draft");
    assert_eq!(state.decomposition_hash, None);
    assert_eq!(read(&project, DECOMPOSITION), before);
}

/// Três perguntas: a Q-01 respondida, a Q-02 em rever e a Q-03 pendente.
fn three_questions(project: &Project) {
    let blocks = [
        question_block("Um?", ""),
        question_block("Dois?", "{ pergunta: Q-01 }"),
        question_block("Tres?", ""),
    ];
    write_round(project, "PRJ-001", &round_of(1, &blocks)).success();
    for (id, option) in [("Q-01", "A"), ("Q-02", "A"), ("Q-01", "B")] {
        passes(
            project,
            &["question", "answer", "PRJ-001", id, "--opcao", option],
        );
    }
}

#[test]
fn ct16_refine_counts_pending_and_review_questions() {
    let project = project_with(&[]);
    three_questions(&project);
    let stdout = passes(&project, &REFINE_ROUND);
    assert_eq!(
        stdout,
        "Rodada 1 de refine registrada em PRJ-001 (teto 2, 2 perguntas abertas).\n"
    );
    let (code, _, stderr) = run(&project, &REFINE_ROUND);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("não reduz as perguntas abertas (2, antes 2)"),
        "{stderr}"
    );

    let project = project_with(&[]);
    three_questions(&project);
    let informed = [&REFINE_ROUND[..], &["--abertas", "5"]].concat();
    let stdout = passes(&project, &informed);
    assert!(
        stdout.contains("(teto 2, 5 perguntas abertas)."),
        "{stdout}"
    );
}

#[test]
fn cb13_without_the_questions_file_the_round_does_not_count() {
    let project = project_with(&[]);
    for _ in 0..2 {
        let stdout = passes(&project, &REFINE_ROUND);
        assert!(stdout.contains("(teto 2)."), "{stdout}");
        assert_eq!(state(&project).rounds.refine_open, None);
    }
    passes(&project, &["project", "new", "Blog"]);
    let round = round_of(1, &[question_block("Um?", "")]);
    write_round(&project, "PRJ-002", &round).success();
    let stdout = passes(&project, &["project", "round", "PRJ-002", "refine"]);
    assert!(
        stdout.contains("(teto 2, 1 perguntas abertas)."),
        "{stdout}"
    );
}
