//! Hooks que o harness mantém no arquivo da ferramenta, no formato do Claude Code, que o Codex também usa (SPEC-050, SPEC-092, SPEC-104).

const METRICS_COLLECT: &str = "vostok metrics collect";

/// Evento, matcher e comando; o `pre-edit` trava a edição da configuração do harness (SPEC-092) e
/// os de fim de turno coletam as métricas (SPEC-104); o `Stop` também avisa dos commits sem
/// liberação (SPEC-103).
const HARNESS_HOOKS: &[(&str, Option<&str>, &str)] = &[
    (
        "SessionStart",
        Some("startup|resume|clear|compact"),
        "vostok hook session-start",
    ),
    ("PreToolUse", Some("Bash"), "vostok hook pre-bash"),
    (
        "PreToolUse",
        Some("Edit|Write|MultiEdit|NotebookEdit"),
        "vostok hook pre-edit",
    ),
    ("Stop", None, METRICS_COLLECT),
    ("Stop", None, "vostok hook stop"),
    ("SubagentStop", None, METRICS_COLLECT),
];

/// O Codex não tem leitor de transcrição: a coleta estima pelo tamanho do texto (RF-04).
fn command_for(tool: &str, command: &str) -> String {
    if command == METRICS_COLLECT && tool == "codex" {
        format!("{command} --tool codex")
    } else {
        command.to_string()
    }
}

/// Acrescenta os hooks do harness que faltam e diz se acrescentou algum. `hooks` ou uma lista de
/// evento que não seja do tipo esperado é trocada, porque o Claude Code não a leria.
pub(crate) fn add_harness_hooks(
    settings: &mut serde_json::Map<String, serde_json::Value>,
    tool: &str,
) -> bool {
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));
    if !hooks.is_object() {
        *hooks = serde_json::json!({});
    }
    let Some(hooks) = hooks.as_object_mut() else {
        return false;
    };
    let mut added = false;
    for (event, matcher, command) in HARNESS_HOOKS {
        let command = command_for(tool, command);
        let entries = hooks.entry(*event).or_insert_with(|| serde_json::json!([]));
        if !entries.is_array() {
            *entries = serde_json::json!([]);
        }
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        if entries.iter().any(|entry| has_command(entry, &command)) {
            continue;
        }
        let hook = serde_json::json!([{ "type": "command", "command": command }]);
        entries.push(match matcher {
            Some(matcher) => serde_json::json!({ "matcher": matcher, "hooks": hook }),
            None => serde_json::json!({ "hooks": hook }),
        });
        added = true;
    }
    added
}

fn has_command(entry: &serde_json::Value, command: &str) -> bool {
    entry["hooks"]
        .as_array()
        .is_some_and(|hooks| hooks.iter().any(|hook| hook["command"] == command))
}
