//! Transcrição e hooks da sessão, comuns aos testes dos avisos de sessão (SPEC-112).

#![allow(dead_code)]

use std::process::Output;

use serde_json::json;

use crate::common::Project;

pub fn call(total: u64) -> String {
    format!(
        "{{\"type\":\"assistant\",\"message\":{{\"id\":\"m\",\"usage\":{{\"input_tokens\":1000,\"cache_creation_input_tokens\":2000,\"cache_read_input_tokens\":{},\"output_tokens\":500000}}}}}}\n",
        total - 3000
    )
}

pub fn run_hook(project: &Project, hook: &str, input: &str) -> Output {
    let output = project
        .vostok()
        .args(["hook", hook])
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    output
}

pub fn pre_bash(project: &Project, command: &str, agent_id: Option<&str>) -> String {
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
