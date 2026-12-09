//! Recusa do commit cru no hook pre-bash (SPEC-106 RF-23).

mod common;
use common::Project;

fn reason(project: &Project, command: &str) -> Option<String> {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command},
    });
    let output = project
        .vostok()
        .args(["hook", "pre-bash"])
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "comando: {command}");
    if output.stdout.is_empty() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let output = &json["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], "deny", "comando: {command}");
    Some(
        output["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_owned(),
    )
}

#[test]
fn pre_bash_raw_commit_is_denied() {
    let project = Project::new();
    let commands = [
        "git commit -m x",
        "git commit-tree HEAD^{tree} -m x",
        "git -C . commit -m x",
        "git -c user.name=a commit -m x",
        "git add . && git commit -m x",
        "git status; git commit --amend",
    ];
    for command in commands {
        let reason = reason(&project, command)
            .unwrap_or_else(|| panic!("não recusou o commit cru: {command}"));
        assert!(reason.contains("[approve-commit-05]"), "comando: {command}");
        assert!(
            reason.contains("vostok commit commit"),
            "comando: {command}"
        );
    }
}

#[test]
fn pre_bash_raw_commit_quoted_as_text_is_allowed() {
    let project = Project::new();
    let pairs = [
        (
            "vostok commit commit -m \"git commit\"",
            "git commit -m \"vostok commit commit\"",
        ),
        ("grep \"git commit\" x", "grep x && git commit -m x"),
        ("git status", "git status && git commit -m y"),
        ("git push", "git push; git commit-tree HEAD^{tree}"),
        ("echo 'git commit-tree'", "echo ok | git commit -F -"),
    ];
    for (allowed, denied) in pairs {
        assert_eq!(reason(&project, allowed), None, "comando: {allowed}");
        let reason = reason(&project, denied)
            .unwrap_or_else(|| panic!("não recusou o commit cru: {denied}"));
        assert!(reason.contains("[approve-commit-05]"), "comando: {denied}");
    }
}
