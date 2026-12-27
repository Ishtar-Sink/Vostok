//! Formato e risco da tarefa no `estado.yml` e as chaves novas da configuração (SPEC-130, TASK-01).

mod common;

use std::fs;
use std::path::PathBuf;

use common::detail_fixture::{create_tasks, profile_plan, score, spec_and_plan, SHORT_SPEC};
use common::Project;
use vostok::commands::task_flow::{format_of, is_high_risk};
use vostok::support::{config_get, config_list};

const ROWS: &str = "| TASK-01 | Um | Faz. | tarefa | desenvolvedor | - | - | RF-01, CT-01 |\n| TASK-02 | Dois | Faz. | tarefa | desenvolvedor | - | - | RF-02 |";
const FACTS: &str = "| TASK-01 | 1 | 0 | não | não | sim |\n| TASK-02 | 1 | 0 | não | não | não |";

fn created() -> Project {
    let project = Project::new();
    let plan = profile_plan(ROWS, FACTS);
    spec_and_plan(&project, "improvement", SHORT_SPEC, &plan);
    score(&project);
    create_tasks(&project);
    project
}

fn state_of(project: &Project, task: &str) -> PathBuf {
    project
        .root()
        .join(format!("vostok/work/tasks/{task}/estado.yml"))
}

fn show(path: &PathBuf) -> String {
    let text = fs::read_to_string(path).unwrap();
    println!("--- estado.yml\n{text}");
    text
}

fn written_state(project: &Project, content: &str) -> PathBuf {
    let path = project.root().join("estado.yml");
    fs::write(&path, content).unwrap();
    show(&path);
    path
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|current| current == line)
}

#[test]
fn task_flow_creation_writes_high_risk_from_the_plan() {
    let project = created();
    for (task, line) in [("TASK-01", "high_risk: sim"), ("TASK-02", "high_risk: não")] {
        let path = state_of(&project, &format!("SPEC-001/{task}"));
        let text = show(&path);
        assert!(has_line(&text, line), "{task}: {text}");
        assert!(!text.lines().any(|current| current.starts_with("flow:")));
        assert_eq!(format_of(&path).unwrap(), 1);
    }
}

#[test]
fn task_flow_quick_task_is_not_high_risk() {
    let project = Project::new();
    project
        .vostok()
        .args(["task", "new", "Corrigir rótulo"])
        .args(["--request", "trocar o rótulo X"])
        .assert()
        .success();
    let text = show(&state_of(&project, "QT-001"));
    assert!(has_line(&text, "high_risk: não"), "{text}");
}

#[test]
fn task_flow_state_with_flow_2_is_read() {
    let project = Project::new();
    for (content, expected) in [
        ("id: TASK-01\nflow: 2\n", 2),
        ("id: TASK-01\nflow: null\n", 1),
        ("id: TASK-01\nflow:\n", 1),
        ("id: TASK-01\n", 1),
    ] {
        let format = format_of(&written_state(&project, content)).unwrap();
        println!("formato lido: {format}");
        assert_eq!(format, expected, "{content}");
    }
}

#[test]
fn task_flow_invalid_flow_is_refused() {
    let project = Project::new();
    let path = written_state(&project, "id: TASK-01\nflow: dois\n");
    let message = format_of(&path).unwrap_err().to_string();
    println!("recusa: {message}");
    let expected = format!(
        "valor inválido de flow em {}: 'dois'; use 1 ou 2",
        path.display()
    );
    assert_eq!(message, expected);
}

#[test]
fn task_flow_missing_state_is_refused() {
    let project = Project::new();
    let missing = project.root().join("nada/estado.yml");
    let config = project.harness().join("config/tasks.yml");
    for result in [
        format_of(&missing).map(|_| ()),
        is_high_risk(&missing, &config).map(|_| ()),
    ] {
        let message = result.unwrap_err().to_string();
        println!("recusa: {message}");
        assert!(message.contains("nada/estado.yml"), "{message}");
    }
}

#[test]
fn task_flow_risk_is_the_judgment_profile_or_the_high_risk_fact() {
    let project = Project::new();
    let config = project.harness().join("config/tasks.yml");
    for (content, expected) in [
        ("profile: julgamento\nhigh_risk: não\n", true),
        ("profile: padrao\nhigh_risk: sim\n", true),
        ("profile: padrao\nhigh_risk: não\n", false),
        ("profile: padrao\n", false),
    ] {
        let risk = is_high_risk(&written_state(&project, content), &config).unwrap();
        println!("de risco: {risk}");
        assert_eq!(risk, expected, "{content}");
    }
}

#[test]
fn task_flow_keys_are_in_the_package_config() {
    let project = Project::new();
    let tasks = project.harness().join("config/tasks.yml");
    for (key, expected) in [
        ("detail_code_max_lines", "15"),
        ("summary_max_chars", "{ plan: 300, done: 600 }"),
    ] {
        let value = config_get(&tasks, key).unwrap();
        println!("{key}: {value}");
        assert_eq!(value, expected);
    }
    for (key, expected) in [
        ("test_pass_marks", ["... ok", "✓", "PASSED"].as_slice()),
        ("test_fail_marks", &["... FAILED", "✗", "×", "FAILED"]),
        ("test_skip_marks", &["... ignored", "↓", "SKIPPED"]),
    ] {
        let marks = config_list(&tasks, key).unwrap();
        println!("{key}: {marks:?}");
        assert_eq!(marks, expected);
    }
    let main = project.harness().join("config/main.yml");
    assert_eq!(config_get(&main, "review.code").unwrap(), "true");
}
