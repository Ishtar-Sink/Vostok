//! Gravador do subconjunto de YAML do arquivo de perguntas (SPEC-105).

use serde_json::{Map, Value};

const INDENT_STEP: usize = 2;

/// Grava o valor em bloco, com todo texto entre aspas duplas, terminando em `\n`.
pub fn emit(value: &Value) -> String {
    let mut out = emit_block(value, 0);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn emit_block(value: &Value, indent: usize) -> String {
    match value {
        Value::Object(map) if !map.is_empty() => emit_map(map, indent),
        Value::Array(items) if !items.is_empty() => emit_list(items, indent),
        other => format!("{}{}\n", " ".repeat(indent), inline(other)),
    }
}

fn emit_map(map: &Map<String, Value>, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let mut out = String::new();
    for (key, value) in map {
        if is_block(value) {
            out.push_str(&format!("{pad}{key}:\n"));
            out.push_str(&emit_block(value, indent + INDENT_STEP));
        } else {
            out.push_str(&format!("{pad}{key}: {}\n", inline(value)));
        }
    }
    out
}

fn emit_list(items: &[Value], indent: usize) -> String {
    let pad = " ".repeat(indent);
    let mut out = String::new();
    for item in items {
        match item {
            Value::Object(map) if !map.is_empty() => {
                let body = emit_map(map, indent + INDENT_STEP);
                out.push_str(&format!("{pad}- {}", &body[indent + INDENT_STEP..]));
            }
            other => out.push_str(&format!("{pad}- {}\n", inline(other))),
        }
    }
    out
}

fn is_block(value: &Value) -> bool {
    match value {
        Value::Object(map) => !map.is_empty(),
        Value::Array(items) => items.iter().any(|item| item.is_object()) && !items.is_empty(),
        _ => false,
    }
}

fn inline(value: &Value) -> String {
    match value {
        Value::String(text) => quote(text),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) if map.is_empty() => "{}".to_string(),
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, value)| format!("{key}: {}", inline(value)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        other => quote(&other.to_string()),
    }
}

fn quote(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
