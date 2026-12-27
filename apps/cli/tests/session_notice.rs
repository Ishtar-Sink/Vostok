//! Testes do aviso do teto de contexto no fim da resposta (SPEC-112 RF-19, CT-18, CB-12, CB-15, CB-16).

mod aval;
mod common;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use aval::{spec_grant, write_spec};
use common::Project;
use serde_json::json;
use vostok::commands::session::context_size;

const PHRASE: &str = "Continue o trabalho de onde parou.";

fn call(total: u64) -> String {
    format!(
        "{{\"type\":\"assistant\",\"message\":{{\"id\":\"m\",\"usage\":{{\"input_tokens\":1000,\"cache_creation_input_tokens\":2000,\"cache_read_input_tokens\":{},\"output_tokens\":500000}}}}}}\n",
        total - 3000
    )
}

fn notice(tokens: u64, ceiling: u64, phrase: &str) -> String {
    format!("Contexto em {tokens} mil tokens, acima do teto de {ceiling} mil. Para uma sessão mais barata, abra outra e cole: \"{phrase}\"")
}

fn append(path: &Path, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    file.write_all(line.as_bytes()).unwrap();
}

fn transcript(project: &Project, name: &str, total: u64) -> PathBuf {
    let path = project.root().join(name);
    append(&path, &call(total));
    path
}

fn run_hook(project: &Project, hook: &str, input: &str) -> Output {
    let output = project
        .vostok()
        .args(["hook", hook])
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    output
}

fn stop_input(transcript: &Path) -> String {
    json!({ "hook_event_name": "Stop", "transcript_path": transcript }).to_string()
}

fn stop(project: &Project, transcript: &Path) -> String {
    let output = run_hook(project, "stop", &stop_input(transcript));
    String::from_utf8(output.stdout).unwrap()
}

fn message(stdout: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(stdout).unwrap();
    assert!(value.get("decision").is_none(), "{stdout}");
    value["systemMessage"].as_str().unwrap().to_string()
}

fn pre_bash(project: &Project, command: &str, agent_id: Option<&str>) -> String {
    let mut input = json!({
        "tool_name": "Bash",
        "tool_input": { "command": command },
        "cwd": project.root(),
        "transcript_path": project.root().join("main.jsonl"),
    });
    if let Some(id) = agent_id {
        input["agent_id"] = json!(id);
    }
    let output = run_hook(project, "pre-bash", &input.to_string());
    String::from_utf8(output.stdout).unwrap()
}

fn session_dir(project: &Project) -> PathBuf {
    project.harness().join(".state/session")
}

#[test]
fn ct18_warns_only_when_the_ceiling_is_crossed() {
    let project = Project::new();
    let path = project.root().join("main.jsonl");
    let steps = [
        (140_000, None),
        (163_000, Some(163)),
        (170_000, None),
        (90_000, None),
        (160_500, Some(160)),
    ];
    for (total, warned) in steps {
        append(&path, &call(total));
        let out = stop(&project, &path);
        match warned {
            Some(tokens) => assert_eq!(message(&out), notice(tokens, 150, PHRASE)),
            None => assert_eq!(out, "", "{total}"),
        }
    }
}

#[test]
fn ct18_the_ceiling_itself_does_not_warn() {
    let project = Project::new();
    let path = transcript(&project, "main.jsonl", 150_000);
    assert_eq!(stop(&project, &path), "");
    append(&path, &call(150_001));
    assert_eq!(message(&stop(&project, &path)), notice(150, 150, PHRASE));
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

#[test]
fn cb16_commit_and_ceiling_share_one_message() {
    let project = Project::new();
    let root = project.root();
    git(root, &["init", "-q", "-b", "main"]);
    project
        .vostok()
        .args(["commit", "check"])
        .assert()
        .success();
    fs::write(root.join("a.txt"), "a\n").unwrap();
    git(root, &["add", "a.txt"]);
    git(root, &["commit", "-q", "-m", "feat: novo"]);
    let hash = git(root, &["rev-parse", "--short", "HEAD"]);
    let path = transcript(&project, "main.jsonl", 163_000);
    assert_eq!(
        message(&stop(&project, &path)),
        format!(
            "Aviso: commits sem liberação: {hash} feat: novo. Use a skill approve-commit.\n{}",
            notice(163, 150, PHRASE)
        )
    );
}

#[test]
fn the_phrase_names_the_item_under_autonomy() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    spec_grant(&project, "SPEC-001", "implemented");
    let path = transcript(&project, "main.jsonl", 163_000);
    assert_eq!(
        message(&stop(&project, &path)),
        notice(163, 150, "Continue a condução da SPEC-001 de onde parou.")
    );
}

#[test]
fn the_ceiling_comes_from_the_metrics_config() {
    let project = Project::new();
    let config = project.harness().join("config/metrics.yml");
    let content = fs::read_to_string(&config).unwrap();
    let changed = content.replace("coordinator_context: 150000", "coordinator_context: 100000");
    assert_ne!(changed, content);
    fs::write(&config, changed).unwrap();
    let path = transcript(&project, "main.jsonl", 120_000);
    assert_eq!(message(&stop(&project, &path)), notice(120, 100, PHRASE));
}

#[test]
fn each_session_warns_once() {
    let project = Project::new();
    let first = transcript(&project, "first.jsonl", 163_000);
    let second = transcript(&project, "second.jsonl", 163_000);
    for path in [&first, &second] {
        assert_eq!(message(&stop(&project, path)), notice(163, 150, PHRASE));
        assert_eq!(stop(&project, path), "");
    }
}

#[test]
fn a_call_without_usage_does_not_rearm_the_warning() {
    let project = Project::new();
    let path = transcript(&project, "main.jsonl", 163_000);
    assert_eq!(message(&stop(&project, &path)), notice(163, 150, PHRASE));
    append(
        &path,
        "{\"type\":\"assistant\",\"message\":{\"id\":\"z\",\"usage\":{\"input_tokens\":0,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":0}}}\n",
    );
    assert_eq!(stop(&project, &path), "");
    append(&path, &call(170_000));
    assert_eq!(stop(&project, &path), "");
}

#[test]
fn cb12_unmeasured_context_is_silent() {
    let project = Project::new();
    let foreign = project.root().join("foreign.jsonl");
    append(&foreign, "{\"type\":\"message\",\"tokens\":999999}\nlixo\n");
    let big = transcript(&project, "main.jsonl", 163_000);
    let inputs = [
        String::new(),
        json!({ "hook_event_name": "Stop" }).to_string(),
        stop_input(&project.root().join("nope.jsonl")),
        stop_input(project.root()),
        stop_input(&foreign),
        json!({ "transcript_path": big, "agent_id": "a1" }).to_string(),
    ];
    for input in inputs {
        let output = run_hook(&project, "stop", &input);
        assert!(output.stdout.is_empty(), "{input}: {:?}", output.stdout);
        assert!(output.stderr.is_empty(), "{input}: {:?}", output.stderr);
    }
}

#[test]
fn an_unwritable_state_keeps_the_exit_code() {
    let project = Project::new();
    fs::create_dir_all(project.harness().join(".state")).unwrap();
    fs::write(session_dir(&project), "arquivo comum").unwrap();
    let path = transcript(&project, "main.jsonl", 163_000);
    assert_eq!(message(&stop(&project, &path)), notice(163, 150, PHRASE));
    assert_eq!(pre_bash(&project, "vostok conduct run SPEC-001", None), "");
}

#[test]
fn pre_bash_notes_only_the_main_session_conduct_and_archive() {
    let project = Project::new();
    let note = session_dir(&project).join("transcript");
    let ignored = [
        ("vostok conduct status SPEC-001", None),
        ("echo vostok conduct run", None),
        ("vostok conduct run SPEC-001", Some("a1")),
    ];
    for (command, agent) in ignored {
        pre_bash(&project, command, agent);
        assert!(!note.exists(), "{command}");
    }
    let expected = project.root().join("main.jsonl");
    for command in [
        "vostok conduct run SPEC-001",
        "cd apps && vostok finalize archive SPEC-001",
    ] {
        pre_bash(&project, command, None);
        assert_eq!(
            fs::read_to_string(&note).unwrap().trim(),
            expected.to_str().unwrap(),
            "{command}"
        );
        fs::remove_file(&note).unwrap();
    }
}

#[test]
fn the_state_keeps_only_paths_and_numbers() {
    let project = Project::new();
    let path = project.root().join("main.jsonl");
    append(
        &path,
        "{\"type\":\"user\",\"message\":{\"content\":\"segredo-da-conversa\"}}\n",
    );
    append(&path, &call(163_000));
    pre_bash(&project, "vostok conduct run SPEC-001", None);
    stop(&project, &path);
    let dir = session_dir(&project);
    let markers: Vec<PathBuf> = fs::read_dir(dir.join("ceiling"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(markers.len(), 1);
    assert_eq!(fs::read_to_string(&markers[0]).unwrap().trim(), "163000");
    for file in markers.iter().chain([&dir.join("transcript")]) {
        let content = fs::read_to_string(file).unwrap();
        assert!(!content.contains("segredo-da-conversa"), "{content}");
    }
}

#[test]
fn only_the_tail_of_a_large_transcript_is_read() {
    let project = Project::new();
    let path = transcript(&project, "main.jsonl", 163_000);
    OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(50 * 1024 * 1024)
        .unwrap();
    assert_eq!(context_size::of_transcript(&path), None);
    append(&path, "\n");
    append(&path, &call(42_000));
    assert_eq!(context_size::of_transcript(&path), Some(42_000));
}
