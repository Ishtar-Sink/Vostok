//! Zerar a contagem de recusas do hook por sessão e no acerto do context load (SPEC-118).

mod common;

use std::fs;

use common::Project;
use vostok::commands::loops::{self, Counters, Scope, Signal, Target};
use vostok::harness::Harness;

const LOAD: &str = "vostok context load | head";
const CONFIG: &str = "echo x > vostok/config/tasks.yml";
const LOAD_KEY: &str = "recusa-hook:regra context-load";
const VOLTAS: &str = "## Voltas detectadas";

fn run_pre_bash(project: &Project, stdin: &str) -> std::process::Output {
    project
        .vostok()
        .args(["hook", "pre-bash"])
        .write_stdin(stdin.to_string())
        .output()
        .expect("rodar vostok hook pre-bash")
}

fn pre_bash(project: &Project, command: &str) -> std::process::Output {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command}
    });
    run_pre_bash(project, &input.to_string())
}

fn reason_of(project: &Project, command: &str) -> String {
    let output = pre_bash(project, command);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout com o JSON do hook");
    value["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn session_start_from(project: &Project, source: &str) -> String {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "SessionStart",
        "source": source
    });
    let output = project
        .vostok()
        .args(["hook", "session-start"])
        .write_stdin(input.to_string())
        .assert()
        .success()
        .get_output()
        .clone();
    String::from_utf8(output.stdout).expect("stdout em UTF-8")
}

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{id}-x.md")),
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
}

fn harness(project: &Project) -> Harness {
    Harness::locate(project.root()).unwrap()
}

fn run_ok(project: &Project, args: &[&str]) {
    project.vostok().args(args).assert().success();
}

fn tallies(project: &Project, scope_file: &str) -> serde_json::Value {
    let path = project
        .harness()
        .join(format!(".state/loops/{scope_file}.json"));
    let Ok(content) = fs::read_to_string(path) else {
        return serde_json::Value::Null;
    };
    let value: serde_json::Value = serde_json::from_str(&content).expect("JSON das contagens");
    value["tallies"].clone()
}

fn assert_no_loop(reason: &str) {
    assert!(!reason.contains(VOLTAS), "{reason}");
}

#[test]
fn reset_session_start_clears_each_session_refusal() {
    let project = Project::new();
    assert_no_loop(&reason_of(&project, LOAD));
    session_start_from(&project, "startup");
    assert_no_loop(&reason_of(&project, LOAD));
    session_start_from(&project, "resume");
    assert_no_loop(&reason_of(&project, LOAD));
    assert!(!project.harness().join("work/voltas/harness.md").exists());
    assert_no_loop(&reason_of(&project, LOAD));
    let reason = reason_of(&project, LOAD);
    assert!(
        reason.contains("- recusa-hook em regra context-load: 3 de 2"),
        "{reason}"
    );
}

#[test]
fn reset_after_compaction_counts_from_one() {
    let project = Project::new();
    for _ in 0..2 {
        reason_of(&project, LOAD);
    }
    session_start_from(&project, "compact");
    assert_no_loop(&reason_of(&project, LOAD));
}

#[test]
fn reset_plain_load_clears_only_the_load_rule() {
    let project = Project::new();
    for command in [CONFIG, CONFIG, LOAD, LOAD] {
        reason_of(&project, command);
    }
    run_ok(&project, &["context", "load"]);
    assert_no_loop(&reason_of(&project, LOAD));
    let reason = reason_of(&project, CONFIG);
    assert!(
        reason.contains("- recusa-hook em regra config-harness: 3 de 2"),
        "{reason}"
    );
}

#[test]
fn reset_failed_load_keeps_the_count() {
    let project = Project::new();
    for _ in 0..2 {
        reason_of(&project, LOAD);
    }
    let status = project
        .vostok()
        .args(["context", "load", "--skill", "inexistente"])
        .output()
        .expect("rodar vostok context load")
        .status;
    assert_ne!(status.code(), Some(0));
    let reason = reason_of(&project, LOAD);
    assert!(reason.contains("context-load: 3 de 2"), "{reason}");
    run_ok(&project, &["context", "load"]);
    for _ in 0..2 {
        assert_no_loop(&reason_of(&project, LOAD));
    }
}

#[test]
fn reset_refusal_tells_to_read_the_saved_file() {
    let project = Project::new();
    let reason = reason_of(&project, "vostok context load > /dev/null");
    assert!(reason.contains("leia esse arquivo inteiro"), "{reason}");
}

#[test]
fn reset_keeps_other_signals() {
    let project = Project::new();
    let harness = harness(&project);
    let adjustments = loops::counter_key(
        Signal::TaskAdjustments,
        &Target::Task("TASK-01".to_string()),
    );
    let mut counters = Counters::open(&harness, &Scope::Harness);
    counters.tally(&adjustments);
    counters.tally(LOAD_KEY);
    counters.save();
    session_start_from(&project, "startup");
    let tallies = tallies(&project, "harness");
    assert_eq!(tallies[adjustments.as_str()], 1, "{tallies}");
    assert!(tallies.get(LOAD_KEY).is_none(), "{tallies}");
}

#[test]
fn reset_clears_the_cited_spec_scope() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "approved");
    reason_of(&project, "echo SPEC-001; vostok context load | head");
    assert_eq!(tallies(&project, "SPEC-001")[LOAD_KEY], 1);
    session_start_from(&project, "startup");
    let tallies = tallies(&project, "SPEC-001");
    assert!(tallies.get(LOAD_KEY).is_none(), "{tallies}");
}

#[test]
fn reset_tolerates_broken_state() {
    let project = Project::new();
    for _ in 0..2 {
        reason_of(&project, LOAD);
    }
    let dir = project.harness().join(".state/loops");
    fs::write(dir.join("SPEC-002.json"), "lixo").unwrap();
    fs::write(dir.join("nome-invalido.json"), "{}").unwrap();
    let output = project
        .vostok()
        .args(["hook", "session-start"])
        .write_stdin(r#"{"source":"startup"}"#)
        .output()
        .expect("rodar vostok hook session-start");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let tallies = tallies(&project, "harness");
    assert!(tallies.get(LOAD_KEY).is_none(), "{tallies}");
}
