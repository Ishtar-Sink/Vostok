//! Estimativa pelos bytes da transcrição nas ferramentas sem leitor (SPEC-104, TASK-04).

mod common;

use std::fs;
use std::process::Output;

use common::metrics::*;
use common::Project;

const NEW_LINE: &str = r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":"mais uma resposta inventada"}}"#;

/// Roda `vostok metrics collect --tool codex` com o stdin, sem exigir sucesso.
fn collect_codex(project: &Project, stdin: &str) -> Output {
    project
        .vostok()
        .args(["metrics", "collect", "--tool", "codex"])
        .write_stdin(stdin.to_string())
        .output()
        .expect("rodar a coleta")
}

/// Bytes das linhas depois da primeira que contém `needle`, com a quebra, divididos por 4.
fn estimated_after(content: &str, needle: &str) -> u64 {
    let start = content
        .lines()
        .position(|line| line.contains(needle))
        .expect("linha com o texto");
    let bytes: usize = content
        .lines()
        .skip(start + 1)
        .map(|line| line.len() + 1)
        .sum();
    bytes as u64 / 4
}

fn collect_ok(output: Output) {
    assert!(output.status.success(), "{}", stderr(&output));
}

fn collect_claude(project: &Project) {
    let path = write_transcript(project, "t/c.jsonl", &fixture("principal.jsonl"));
    collect_ok(collect(project, &hook_input(&path, "Stop")));
}

#[test]
fn estimate_codex_marks_estimate_and_claude_marks_transcript() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    task_dir(&project, "SPEC-901", "TASK-01");
    collect_claude(&project);
    let codex = fixture("codex.jsonl");
    let path = write_transcript(&project, "t/x.jsonl", &codex);
    collect_ok(collect_codex(&project, &hook_input(&path, "Stop")));
    assert_eq!(
        metrics(&project, "SPEC-900", "TASK-01").source,
        "transcript"
    );
    let task = metrics(&project, "SPEC-901", "TASK-01");
    assert_eq!(task.source, "estimate");
    assert_eq!(task.input, estimated_after(&codex, "TASK-01"));
    assert_eq!(
        [task.cache_read, task.cache_write, task.output, task.calls],
        [0, 0, 0, 0]
    );
    assert_eq!(task.equivalent, task.input);
    assert_eq!(task.turns, 1);
}

#[test]
fn estimate_counts_only_new_bytes() {
    let project = Project::new();
    task_dir(&project, "SPEC-901", "TASK-01");
    let path = write_transcript(&project, "t/x.jsonl", &fixture("codex.jsonl"));
    let stdin = hook_input(&path, "Stop");
    collect_ok(collect_codex(&project, &stdin));
    let before = metrics(&project, "SPEC-901", "TASK-01").input;
    append(&path, &format!("{NEW_LINE}\n"));
    collect_ok(collect_codex(&project, &stdin));
    let after = metrics(&project, "SPEC-901", "TASK-01").input;
    assert_eq!(after - before, (NEW_LINE.len() as u64 + 1) / 4);
    let file = metrics_path(&project, "SPEC-901", "TASK-01");
    let saved = fs::read(&file).expect("ler o arquivo");
    collect_ok(collect_codex(&project, &stdin));
    assert_eq!(fs::read(&file).expect("ler o arquivo"), saved);
}

#[test]
fn estimate_and_transcript_in_same_file_is_mixed() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    collect_claude(&project);
    let copy = fixture("codex.jsonl").replace("SPEC-901", "SPEC-900");
    let path = write_transcript(&project, "t/x.jsonl", &copy);
    collect_ok(collect_codex(&project, &hook_input(&path, "Stop")));
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!(task.source, "mixed");
    assert_eq!(task.calls, 10);
    assert_eq!(task.input, 100 + estimated_after(&copy, "TASK-01"));
}

#[test]
fn estimate_failures_exit_zero() {
    let project = Project::new();
    let missing = project.root().join("t/nao-existe.jsonl");
    let output = collect_codex(&project, &hook_input(&missing, "Stop"));
    assert!(output.status.success());
    assert!(stderr(&output).contains("Aviso"), "{}", stderr(&output));
}
