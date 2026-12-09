//! Testes da instalação dos hooks de coleta de métricas pelo init e pelo update (SPEC-104, TASK-09).

mod common;

use std::fs;

use common::vostok_at;
use tempfile::TempDir;

const SETTINGS: &str = ".claude/settings.json";
const CODEX: &str = ".codex/hooks.json";
const COLLECT: &str = "vostok metrics collect";
const COLLECT_CODEX: &str = "vostok metrics collect --tool codex";
const STOP_HOOK: &str = "vostok hook stop";

fn run(dir: &TempDir, args: &[&str]) -> String {
    let output = vostok_at(dir.path())
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn init(dir: &TempDir) -> String {
    run(dir, &["init", "--yes"])
}

fn update(dir: &TempDir) -> String {
    run(dir, &["update"])
}

fn read(dir: &TempDir, relative: &str) -> String {
    fs::read_to_string(dir.path().join(relative)).expect("ler o arquivo")
}

fn write(dir: &TempDir, relative: &str, content: &str) {
    let path = dir.path().join(relative);
    fs::create_dir_all(path.parent().expect("pasta-mãe")).expect("criar a pasta");
    fs::write(path, content).expect("gravar o arquivo");
}

fn json(dir: &TempDir, relative: &str) -> serde_json::Value {
    serde_json::from_str(&read(dir, relative)).expect("JSON válido")
}

fn commands(value: &serde_json::Value, event: &str) -> Vec<String> {
    value["hooks"][event]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|entry| entry["hooks"].as_array().into_iter().flatten())
        .filter_map(|hook| hook["command"].as_str().map(str::to_string))
        .collect()
}

fn use_tool(dir: &TempDir, tool: &str) {
    let main = read(dir, "vostok/config/main.yml");
    assert!(main.contains("tool: claude-code"));
    let main = main.replacen("tool: claude-code", &format!("tool: {tool}"), 1);
    write(dir, "vostok/config/main.yml", &main);
}

fn workspace() -> TempDir {
    let dir = TempDir::new().expect("criar pasta temporária");
    init(&dir);
    dir
}

#[test]
fn metrics_hooks_init_writes_stop_and_subagent_stop() {
    let dir = workspace();
    let value = json(&dir, SETTINGS);
    assert_eq!(commands(&value, "Stop"), [COLLECT, STOP_HOOK]);
    assert_eq!(commands(&value, "SubagentStop"), [COLLECT]);
    let stop = &value["hooks"]["Stop"][0];
    assert!(stop.get("matcher").is_none(), "{stop}");
    assert_eq!(stop["hooks"][0]["type"], "command");
}

#[test]
fn metrics_hooks_update_twice_keeps_user_hooks_without_duplicating() {
    let dir = workspace();
    let user = r#"{"permissions": {"allow": ["Bash(ls)"]}, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "meu-aviso"}]}]}}"#;
    write(&dir, SETTINGS, user);
    update(&dir);
    let first = read(&dir, SETTINGS);
    update(&dir);
    let value = json(&dir, SETTINGS);
    assert_eq!(commands(&value, "Stop"), ["meu-aviso", COLLECT, STOP_HOOK]);
    assert_eq!(commands(&value, "SubagentStop"), [COLLECT]);
    assert_eq!(
        value["permissions"]["allow"],
        serde_json::json!(["Bash(ls)"])
    );
    assert_eq!(read(&dir, SETTINGS), first);
}

#[test]
fn metrics_hooks_update_restores_a_removed_stop() {
    let dir = workspace();
    let mut value = json(&dir, SETTINGS);
    value["hooks"]
        .as_object_mut()
        .expect("hooks é objeto")
        .remove("Stop");
    write(&dir, SETTINGS, &value.to_string());
    let output = update(&dir);
    assert_eq!(
        commands(&json(&dir, SETTINGS), "Stop"),
        [COLLECT, STOP_HOOK]
    );
    assert!(
        output.contains("Hooks de Claude Code atualizados: .claude/settings.json"),
        "{output}"
    );
}

#[test]
fn metrics_hooks_codex_collects_with_the_tool_flag() {
    let dir = workspace();
    use_tool(&dir, "codex");
    update(&dir);
    let value = json(&dir, CODEX);
    assert_eq!(commands(&value, "Stop"), [COLLECT_CODEX, STOP_HOOK]);
    assert_eq!(commands(&value, "SubagentStop"), [COLLECT_CODEX]);
}

#[test]
fn metrics_hooks_invalid_settings_get_no_hook() {
    let dir = workspace();
    write(&dir, SETTINGS, "{ inválido");
    let output = update(&dir);
    let warning =
        "Aviso: .claude/settings.json não é um JSON válido; os hooks do harness não foram gravados.";
    assert!(output.contains(warning), "{output}");
    assert_eq!(read(&dir, SETTINGS), "{ inválido");
}

#[test]
fn metrics_hooks_update_adds_the_stop_hook_to_an_old_install() {
    let dir = workspace();
    write(
        &dir,
        SETTINGS,
        r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "vostok metrics collect"}]}]}}"#,
    );
    update(&dir);
    update(&dir);
    assert_eq!(
        commands(&json(&dir, SETTINGS), "Stop"),
        [COLLECT, STOP_HOOK]
    );
}
