//! "Onde você estava" no início da sessão (SPEC-112).

mod aval;
mod common;

use std::fs;

use aval::{conduct_grant, set_task_status, stdout_of, write_spec, write_task};
use common::Project;
use vostok::commands::loops::{self, Observation, Scope, Signal, Target};
use vostok::harness::Harness;

const TITLE: &str = "## Onde você estava";

fn start(project: &Project, source: &str) -> String {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "SessionStart",
        "source": source
    });
    let mut command = project.vostok();
    command
        .args(["hook", "session-start"])
        .write_stdin(input.to_string());
    stdout_of(&mut command)
}

fn grant(project: &Project, id: &str) {
    project
        .vostok()
        .args(["spec", "autonomy", "grant", id])
        .args(["--ate", "implemented", "--motivo", "conduza"])
        .assert()
        .success();
}

fn decisions(project: &Project, id: &str, count: usize, text: &str) {
    let folder = project.harness().join("work/decisoes");
    fs::create_dir_all(&folder).unwrap();
    let mut content = String::from(
        "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n",
    );
    for number in 1..=count {
        content.push_str(&format!(
            "| {number} | 2026-01-01T00:00:00Z | plan-tasks | {text} {number} | C1 | {id} |\n"
        ));
    }
    fs::write(folder.join(format!("{id}.md")), content).unwrap();
}

fn section(output: &str) -> &str {
    let at = output
        .find(TITLE)
        .unwrap_or_else(|| panic!("sem a seção em:\n{output}"));
    &output[at..]
}

fn block<'a>(section: &'a str, id: &str) -> &'a str {
    let heading = format!("### {id}\n");
    let at = section
        .find(&heading)
        .unwrap_or_else(|| panic!("falta {id} em:\n{section}"));
    let rest = &section[at + heading.len()..];
    &rest[..rest.find("\n### ").unwrap_or(rest.len())]
}

fn assert_lines(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "falta '{line}' em:\n{text}");
    }
}

/// Cada trecho existe e começa depois do anterior.
fn assert_order(text: &str, lines: &[&str]) {
    let mut from = 0;
    for line in lines {
        let at = text[from..]
            .find(line)
            .unwrap_or_else(|| panic!("falta '{line}' nesta ordem em:\n{text}"));
        from += at + line.len();
    }
}

fn working_project() -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "approved");
    grant(&project, "SPEC-001");
    write_task(&project, "SPEC-001", "TASK-01", "in_progress", true);
    project
}

#[test]
fn ct19_section_shows_on_startup_clear_and_compact() {
    let project = working_project();
    for source in ["startup", "clear", "compact"] {
        let output = start(&project, source);
        assert_lines(section(&output), &["### SPEC-001", "- Próximo: "]);
    }
}

#[test]
fn cb17_resume_has_no_section() {
    let project = working_project();
    assert_lines(&start(&project, "startup"), &[TITLE]);
    assert!(!start(&project, "resume").contains(TITLE));
    let mut without_input = project.vostok();
    without_input.args(["hook", "session-start"]);
    assert!(!stdout_of(&mut without_input).contains(TITLE));
}

#[test]
fn cb17_without_work_there_is_no_section() {
    let project = Project::new();
    for source in ["startup", "clear", "compact"] {
        let output = start(&project, source);
        assert!(!output.contains(TITLE), "{source}: {output}");
    }
}

#[test]
fn ct20_shows_next_step_five_decisions_and_the_command() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "approved");
    grant(&project, "SPEC-001");
    decisions(&project, "SPEC-001", 8, "decisao");
    let output = start(&project, "startup");
    let text = section(&output);
    assert_lines(
        text,
        &[
            "### SPEC-001",
            "- Aval: ativo até implemented, desde ",
            "- Próximo: plan-tasks SPEC-001",
            "- Últimas decisões:\n  - 4 (plan-tasks): decisao 4\n  - 5 (plan-tasks): decisao 5\n  - 6 (plan-tasks): decisao 6\n  - 7 (plan-tasks): decisao 7\n  - 8 (plan-tasks): decisao 8\n",
            "- Voltas abertas: nenhuma.",
            "- Para continuar: `vostok conduct run SPEC-001`",
        ],
    );
    assert!(!text.contains("decisao 3"), "{text}");
}

fn observe_loop(project: &Project) {
    let harness = Harness::locate(project.root()).unwrap();
    loops::observe(
        &harness,
        &Scope::Spec("SPEC-001".into()),
        Observation {
            signal: Signal::TaskAdjustments,
            target: Target::Task("TASK-01".into()),
            signature: "abc123".into(),
            count: 5,
            detail: String::new(),
        },
    );
}

#[test]
fn items_show_tasks_loops_and_no_aval() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "approved");
    grant(&project, "SPEC-001");
    for (task, status) in [
        ("TASK-01", "in_progress"),
        ("TASK-02", "queued"),
        ("TASK-03", "awaiting_review"),
        ("TASK-04", "executed"),
        ("TASK-05", "done"),
        ("TASK-06", "approved"),
    ] {
        write_task(&project, "SPEC-001", task, status, true);
    }
    write_spec(&project, "SPEC-002", "planned");
    write_task(&project, "SPEC-002", "TASK-01", "in_progress", true);
    observe_loop(&project);
    let output = start(&project, "compact");
    let text = section(&output);
    assert_order(&output, &["Rode agora `vostok context load", TITLE]);
    assert_order(text, &["### SPEC-001\n", "### SPEC-002\n"]);
    assert_order(
        block(text, "SPEC-001"),
        &[
            "- Aval: ativo",
            "- Próximo: ",
            "- Tarefas in_progress: TASK-01\n",
            "- Tarefas queued: TASK-02\n",
            "- Tarefas awaiting_review: TASK-03\n",
            "- Tarefas executed: TASK-04\n",
            "- Tarefas approved: TASK-06\n",
            "- Voltas abertas:\n  - ajustes-tarefa em TASK-01: 5 de 4",
            "- Para continuar: ",
        ],
    );
    let second = block(text, "SPEC-002");
    assert_order(
        second,
        &["- Aval: nenhum ativo.", "- Tarefas in_progress: TASK-01"],
    );
    assert!(!second.contains("Para continuar"), "{second}");
    assert!(!second.contains("Últimas decisões"), "{second}");
    assert!(!text.contains("TASK-05"), "{text}");
}

#[test]
fn task_aval_and_quick_task_have_their_item() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "approved", true);
    write_task(&project, "SPEC-001", "TASK-02", "in_progress", true);
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    stdout_of(
        project
            .vostok()
            .args(["task", "new", "Rótulo", "--request", "corrigir"]),
    );
    set_task_status(&project, "QT-001", ".", "in_progress");
    let output = start(&project, "startup");
    let text = section(&output);
    assert_lines(
        block(text, "SPEC-001/TASK-01"),
        &[
            "- Tarefas approved: TASK-01",
            "- Para continuar: `vostok conduct run SPEC-001/TASK-01`",
        ],
    );
    let spec = block(text, "SPEC-001");
    assert_lines(spec, &["- Tarefas in_progress: TASK-02"]);
    assert!(!spec.contains("TASK-01"), "{spec}");
    assert_lines(
        block(text, "QT-001"),
        &["- Aval: nenhum ativo.", "- Tarefas in_progress: QT-001"],
    );
}

#[test]
fn ct21_ten_items_stay_below_the_limit() {
    let project = Project::new();
    let long = "a".repeat(400);
    for number in 1..=10 {
        let id = format!("SPEC-{number:03}");
        write_spec(&project, &id, "approved");
        grant(&project, &id);
        decisions(&project, &id, 8, &long);
    }
    let output = start(&project, "startup");
    let size = output.chars().count();
    assert!(size < 10_000, "{size}");
    let text = section(&output);
    assert!(text.contains("### SPEC-001\n"), "{text}");
    assert!(!text.contains("### SPEC-010"), "{text}");
    let shown = text.matches("\n### ").count();
    let expected = format!(
        "Ficaram de fora {} item(ns); o próximo está em SPEC-{:03}.",
        10 - shown,
        shown + 1
    );
    assert_eq!(output.lines().last(), Some(expected.as_str()), "{text}");
}

#[test]
fn long_decision_text_is_cut() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "approved");
    grant(&project, "SPEC-001");
    decisions(&project, "SPEC-001", 1, &"a".repeat(400));
    let output = start(&project, "startup");
    let line = section(&output)
        .lines()
        .find(|line| line.starts_with("  - 1 (plan-tasks): "))
        .unwrap_or_else(|| panic!("sem a decisão em:\n{output}"));
    let expected = format!("  - 1 (plan-tasks): {}...", "a".repeat(160));
    assert_eq!(line, expected);
}
