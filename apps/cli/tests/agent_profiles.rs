//! Ferramentas e turnos por persona nas definições de subagente (RF-24 a RF-26, CT-24 a CT-26, CB-11).

mod common;

use std::fs;
use std::path::Path;

use common::vostok_at;
use tempfile::TempDir;

const READ_TOOLS: &str = "Bash, Read, Grep, Glob";
const EDIT_TOOLS: &str = "Bash, Read, Grep, Glob, Edit, Write";

fn installed(tools: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", tools])
        .assert()
        .success();
    dir
}

fn update(dir: &Path) {
    vostok_at(dir).arg("update").assert().success();
}

fn front_matter(dir: &Path, name: &str) -> String {
    let text = fs::read_to_string(dir.join(format!(".claude/agents/vostok-{name}.md"))).unwrap();
    let end = text[4..].find("---\n").unwrap() + 4 + "---\n".len();
    text[..end].to_string()
}

fn custom_persona(dir: &Path, name: &str) {
    let folder = dir.join("vostok/personas/custom");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{name}.md")),
        format!(
            "---\nname: {name}\ntitle: {name}\ndescription: \"Persona do projeto.\"\n---\n\n# Persona: {name}\n"
        ),
    )
    .unwrap();
}

#[test]
fn ct24_claude_code_agents_get_the_persona_tools() {
    let dir = installed("claude-code");
    update(dir.path());
    let revisor = front_matter(dir.path(), "revisor");
    assert!(
        revisor.contains(&format!("\ntools: {READ_TOOLS}\n")),
        "{revisor}"
    );
    for name in [
        "planejador",
        "arquiteto",
        "engenheiro",
        "qa-lead",
        "desenvolvedor",
    ] {
        let agent = front_matter(dir.path(), name);
        assert!(
            agent.contains(&format!("\ntools: {EDIT_TOOLS}\n")),
            "{name}: {agent}"
        );
    }
    for name in ["qa", "ui-ux-designer"] {
        let agent = front_matter(dir.path(), name);
        assert!(!agent.contains("tools:"), "{name}: {agent}");
    }
}

#[test]
fn ct25_claude_code_agents_get_the_persona_turns() {
    let dir = installed("claude-code");
    update(dir.path());
    for (name, turns) in [
        ("arquiteto", 60),
        ("desenvolvedor", 60),
        ("ui-ux-designer", 60),
        ("qa", 30),
        ("engenheiro", 30),
        ("qa-lead", 30),
        ("planejador", 30),
        ("revisor", 30),
    ] {
        let agent = front_matter(dir.path(), name);
        assert!(
            agent.contains(&format!("\nmodel: inherit\nmaxTurns: {turns}\n")),
            "{name}: {agent}"
        );
    }
}

#[test]
fn ct24_custom_test_reviewer_gets_the_edit_tools() {
    let dir = installed("claude-code");
    custom_persona(dir.path(), "test-reviewer");
    update(dir.path());
    assert_eq!(
        front_matter(dir.path(), "test-reviewer"),
        format!(
            "---\nname: vostok-test-reviewer\ndescription: \"Persona do projeto.\"\nmodel: inherit\nmaxTurns: 30\ntools: {EDIT_TOOLS}\n---\n"
        )
    );
}

#[test]
fn ct26_custom_persona_has_no_tools_and_30_turns() {
    let dir = installed("claude-code");
    custom_persona(dir.path(), "analista");
    update(dir.path());
    assert_eq!(
        front_matter(dir.path(), "analista"),
        "---\nname: vostok-analista\ndescription: \"Persona do projeto.\"\nmodel: inherit\nmaxTurns: 30\n---\n"
    );
}

#[test]
fn profile_fields_only_for_claude_code() {
    for tools in ["cursor", "codex"] {
        let dir = installed(tools);
        update(dir.path());
        for agents in [".cursor/agents", ".codex/agents"] {
            let Ok(entries) = fs::read_dir(dir.path().join(agents)) else {
                continue;
            };
            for entry in entries.flatten() {
                let content = fs::read_to_string(entry.path()).unwrap();
                assert!(!content.contains("maxTurns"), "{tools}: {content}");
                assert!(!content.contains("tools"), "{tools}: {content}");
            }
        }
    }
}
