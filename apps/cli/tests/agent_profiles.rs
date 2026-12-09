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
        ("engenheiro", 60),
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

fn models_file(dir: &Path) -> std::path::PathBuf {
    dir.join("vostok/config/models.yml")
}

fn turns_of(dir: &Path, name: &str) -> String {
    let agent = front_matter(dir, name);
    agent
        .lines()
        .find(|line| line.starts_with("maxTurns:"))
        .unwrap_or_else(|| panic!("{name}: {agent}"))
        .to_string()
}

fn update_output(dir: &Path) -> String {
    let output = vostok_at(dir).arg("update").assert().success();
    String::from_utf8_lossy(&output.get_output().stdout).into_owned()
}

#[test]
fn ct01_shipped_models_file_has_the_nine_turn_values() {
    let dir = installed("claude-code");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    for line in [
        "  revisor: 30",
        "  planejador: 30",
        "  arquiteto: 60",
        "  engenheiro: 60",
        "  qa-lead: 30",
        "  test-reviewer: 30",
        "  desenvolvedor: 60",
        "  ui-ux-designer: 60",
        "  qa: 30",
    ] {
        assert!(
            content.contains(&format!("\n{line}\n")),
            "{line}\n{content}"
        );
    }
    assert!(content.contains("\nmax_turns:\n"), "{content}");
    update(dir.path());
    assert_eq!(turns_of(dir.path(), "engenheiro"), "maxTurns: 60");
    assert_eq!(turns_of(dir.path(), "revisor"), "maxTurns: 30");
}

#[test]
fn ct02_project_turns_win_over_the_shipped_ones() {
    let dir = installed("claude-code");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    fs::write(
        models_file(dir.path()),
        content.replace("  revisor: 30\n", "  revisor: 45\n"),
    )
    .unwrap();
    update(dir.path());
    assert_eq!(turns_of(dir.path(), "revisor"), "maxTurns: 45");
    assert_eq!(turns_of(dir.path(), "engenheiro"), "maxTurns: 60");
}

#[test]
fn ct03_custom_persona_gets_30_without_entry_and_the_entry_value_with_one() {
    let dir = installed("claude-code");
    custom_persona(dir.path(), "designer");
    update(dir.path());
    assert_eq!(turns_of(dir.path(), "designer"), "maxTurns: 30");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    fs::write(
        models_file(dir.path()),
        content.replace("  qa: 30\n", "  qa: 30\n  designer: 80\n  fantasma: 99\n"),
    )
    .unwrap();
    update(dir.path());
    assert_eq!(turns_of(dir.path(), "designer"), "maxTurns: 80");
    assert!(!dir
        .path()
        .join(".claude/agents/vostok-fantasma.md")
        .exists());
}

#[test]
fn cb03_empty_map_gives_every_persona_the_shipped_value() {
    let dir = installed("claude-code");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    let start = content.find("max_turns:").unwrap();
    fs::write(
        models_file(dir.path()),
        format!("{}max_turns: {{}}\n", &content[..start]),
    )
    .unwrap();
    update(dir.path());
    assert_eq!(turns_of(dir.path(), "engenheiro"), "maxTurns: 60");
    assert_eq!(turns_of(dir.path(), "desenvolvedor"), "maxTurns: 60");
    assert_eq!(turns_of(dir.path(), "qa"), "maxTurns: 30");
}

#[test]
fn ct04_update_adds_the_missing_block_in_one_line_and_keeps_overrides() {
    let dir = installed("claude-code");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    let start = content.find("\n# Turnos máximos").unwrap();
    let old = format!("{}\n", content[..start].trim_end());
    fs::write(models_file(dir.path()), &old).unwrap();
    let output = update_output(dir.path());
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("max_turns"))
            .collect::<Vec<_>>(),
        ["Configuração acrescentada: config/models.yml: max_turns"],
        "{output}"
    );
    let updated = fs::read_to_string(models_file(dir.path())).unwrap();
    assert!(updated.starts_with(&old), "{updated}");
    assert!(
        updated.contains("\nmax_turns:\n  revisor: 30\n"),
        "{updated}"
    );
    assert_eq!(turns_of(dir.path(), "engenheiro"), "maxTurns: 60");
}

#[test]
fn ct05_saved_project_value_is_kept_by_the_update() {
    let dir = installed("claude-code");
    let content = fs::read_to_string(models_file(dir.path())).unwrap();
    fs::write(
        models_file(dir.path()),
        content.replace("  engenheiro: 60\n", "  engenheiro: 30\n"),
    )
    .unwrap();
    update(dir.path());
    update(dir.path());
    assert!(fs::read_to_string(models_file(dir.path()))
        .unwrap()
        .contains("  engenheiro: 30\n"));
    assert_eq!(turns_of(dir.path(), "engenheiro"), "maxTurns: 30");
}

#[test]
fn ct06_invalid_turns_warn_with_the_persona_and_use_the_shipped_value() {
    for bad in ["0", "-5", "abc"] {
        let dir = installed("claude-code");
        let content = fs::read_to_string(models_file(dir.path())).unwrap();
        fs::write(
            models_file(dir.path()),
            content.replace("  qa: 30\n", &format!("  qa: {bad}\n")),
        )
        .unwrap();
        let output = update_output(dir.path());
        let warnings: Vec<&str> = output
            .lines()
            .filter(|l| l.starts_with("Aviso: max_turns"))
            .collect();
        assert_eq!(
            warnings,
            ["Aviso: max_turns.qa inválido (1 a 500); usado o valor do pacote"],
            "{bad}: {output}"
        );
        assert_eq!(turns_of(dir.path(), "qa"), "maxTurns: 30", "{bad}");
    }
}

#[test]
fn cb05_other_tools_do_not_get_turns_from_the_map() {
    let dir = installed("cursor");
    update(dir.path());
    let entries = fs::read_dir(dir.path().join(".cursor/agents")).unwrap();
    let mut count = 0;
    for entry in entries.flatten() {
        count += 1;
        let content = fs::read_to_string(entry.path()).unwrap();
        assert!(!content.contains("maxTurns"), "{content}");
    }
    assert!(count > 0);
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
