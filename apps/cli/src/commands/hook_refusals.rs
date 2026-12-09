//! Contagem das recusas do hook por regra e o zerar dela (SPEC-050, SPEC-118).

use std::fs;
use std::path::Path;

use crate::commands::loops::{self, Counters, Observation, Scope, Signal, Target};
use crate::commands::spec;
use crate::harness::Harness;

/// Regra do hook para o carregamento do contexto com a saída descartada.
pub const LOAD_RULE: &str = "context-load";

/// Regra do hook para a escrita em `config/` do harness.
pub const CONFIG_RULE: &str = "config-harness";

/// Regras do hook cuja contagem recomeça a cada sessão.
pub const RULES: [&str; 2] = [LOAD_RULE, CONFIG_RULE];

/// Conta a recusa da regra e, acima do teto, grava a volta na spec citada no comando ou no
/// registro do harness; sem harness ou sem volta, devolve vazio.
pub fn hook_loop_block(command: &str, cwd: &Path, rule: &str, detail: &str) -> String {
    let Ok(harness) = Harness::locate(&crate::support::lexical(cwd)) else {
        return String::new();
    };
    let scope = cited_spec(&harness, command).map_or(Scope::Harness, Scope::Spec);
    let target = Target::Rule(rule.to_string());
    let mut counters = Counters::open(&harness, &scope);
    let count = counters.tally(&loops::counter_key(Signal::HookRefusal, &target));
    counters.save();
    let observation = Observation {
        signal: Signal::HookRefusal,
        target,
        signature: loops::signature(&[rule]),
        count,
        detail: detail.to_string(),
    };
    match loops::observe(&harness, &scope, observation) {
        Some(found) => loops::block_for(&harness, &scope, &[found]),
        None => String::new(),
    }
}

/// Primeira spec existente que o texto do comando cita pelo ID.
fn cited_spec(harness: &Harness, command: &str) -> Option<String> {
    let prefix = crate::support::config_get(&harness.config_file("specs.yml"), "id.prefix")
        .unwrap_or_else(|_| "SPEC".to_string());
    let chars: Vec<char> = command.chars().collect();
    let needle: Vec<char> = format!("{prefix}-").chars().collect();
    let mut index = 0;
    while index + needle.len() <= chars.len() {
        let before_ok = index == 0 || !chars[index - 1].is_alphanumeric();
        if before_ok && chars[index..index + needle.len()] == needle[..] {
            let start = index + needle.len();
            let digits: String = chars[start..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                let id = format!("{prefix}-{digits}");
                if spec::autonomy_state(harness, &id).is_ok() {
                    return Some(id);
                }
            }
        }
        index += 1;
    }
    None
}

/// Zera a contagem das regras pedidas em todos os escopos de `<paths.state>/loops/`; arquivo com
/// nome que não é escopo é ignorado, para que o hook de início nunca quebre a sessão.
pub fn reset(harness: &Harness, rules: &[&str]) {
    let state = harness
        .path("state")
        .unwrap_or_else(|_| harness.root.join(".state"));
    let Ok(entries) = fs::read_dir(state.join("loops")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(scope) = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| Scope::parse(stem).ok())
        else {
            continue;
        };
        let mut counters = Counters::open(harness, &scope);
        for rule in rules {
            counters.reset(&loops::counter_key(
                Signal::HookRefusal,
                &Target::Rule((*rule).to_string()),
            ));
        }
        counters.save();
    }
}

/// Recusa do `pre-bash`: o motivo, com o bloco de voltas quando a regra repetiu acima do teto.
pub(crate) fn refuse(
    command: &str,
    cwd: &Path,
    rule: &str,
    detail: &str,
    reason: String,
) -> serde_json::Value {
    let block = hook_loop_block(command, cwd, rule, detail);
    if block.is_empty() {
        deny_with(reason)
    } else {
        deny_with(format!("{reason}\n\n{block}"))
    }
}

pub(crate) fn deny_with(reason: String) -> serde_json::Value {
    serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason
        }
    })
}
