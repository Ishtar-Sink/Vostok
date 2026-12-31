//! Troca dos valores desligados de fábrica no config/tasks.yml instalado pelos ligados do pacote (SPEC-123, RF-03 a RF-05, RN-01)
//! e nível da subtarefa no config/hierarchy.yml, que a mescla das configurações não alcança por ser lista (SPEC-116, RF-15).

use std::fs;

use anyhow::{Context, Result};

use crate::harness::Harness;

const TASKS_FILE: &str = "config/tasks.yml";
const HIERARCHY_FILE: &str = "config/hierarchy.yml";
const LEVELS_KEY: &str = "levels:";
const SUBTASK_KIND: &str = "kind: subtask";
const SUBTASK_LEVEL: &str =
    "  - kind: subtask\n    prefix: SUB\n    dir: tasks\n    scope: parent\n";

struct FactorySwap {
    key: &'static str,
    off: &'static str,
    on: &'static str,
}

const FACTORY_SWAPS: &[FactorySwap] = &[
    FactorySwap {
        key: "detail_single_pass",
        off: "[]",
        on: "[mecanica, padrao]",
    },
    FactorySwap {
        key: "detail_model_by_profile",
        off: "false",
        on: "true",
    },
];

pub(crate) fn swap_factory_values(harness: &Harness) -> Result<Vec<String>> {
    let mut lines = swap_task_values(harness)?;
    if add_subtask_level(harness)? {
        lines.push("Configuração: hierarchy.yml: nível subtask acrescentado".to_string());
    }
    Ok(lines)
}

fn add_subtask_level(harness: &Harness) -> Result<bool> {
    let path = harness.root.join(HIERARCHY_FILE);
    if !path.exists() {
        return Ok(false);
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let Some(updated) = with_subtask_level(&content) else {
        return Ok(false);
    };
    crate::safe_write::write(&path, updated)?;
    Ok(true)
}

/// O arquivo com o nível no fim da lista; `None` quando ele já está lá ou não há lista.
fn with_subtask_level(content: &str) -> Option<String> {
    let is_subtask = |line: &str| {
        line.trim_start_matches([' ', '-'])
            .starts_with(SUBTASK_KIND)
    };
    if content.lines().any(is_subtask) {
        return None;
    }
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.iter().position(|line| line.starts_with(LEVELS_KEY))? + 1;
    let is_outside = |line: &&str| !line.is_empty() && !line.starts_with([' ', '#']);
    let length = lines[start..].iter().position(is_outside);
    let end = length.map_or(lines.len(), |length| start + length);
    let last = lines[start..end]
        .iter()
        .rposition(|line| line.starts_with(' '))?;
    let (before, after) = lines.split_at(start + last + 1);
    let joined = |lines: &[&str]| {
        lines
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    };
    Some(format!(
        "{}{SUBTASK_LEVEL}{}",
        joined(before),
        joined(after)
    ))
}

fn swap_task_values(harness: &Harness) -> Result<Vec<String>> {
    let path = harness.root.join(TASKS_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let (swapped, lines) = swap_in(&content);
    if !lines.is_empty() {
        crate::safe_write::write(&path, swapped)?;
    }
    Ok(lines)
}

fn swap_in(content: &str) -> (String, Vec<String>) {
    let mut announced = Vec::new();
    let mut result = String::new();
    for line in content.lines() {
        let swapped = FACTORY_SWAPS
            .iter()
            .find_map(|swap| swap_line(line, swap).map(|new| (swap, new)));
        match swapped {
            Some((swap, new)) => {
                announced.push(format!(
                    "Configuração: {} {} -> {} (valor de fábrica)",
                    swap.key, swap.off, swap.on
                ));
                result.push_str(&new);
            }
            None => result.push_str(line),
        }
        result.push('\n');
    }
    (result, announced)
}

fn swap_line(line: &str, swap: &FactorySwap) -> Option<String> {
    let rest = line.strip_prefix(swap.key)?.strip_prefix(':')?;
    let comment_at = comment_start(rest);
    let (value, tail) = rest.split_at(comment_at.unwrap_or(rest.len()));
    if value.trim() != swap.off {
        return None;
    }
    Some(format!("{}: {}{}", swap.key, swap.on, tail))
}

/// O comentário começa no `#` precedido de espaço ou tab; o recuo vai junto com ele.
fn comment_start(text: &str) -> Option<usize> {
    let hash = text
        .char_indices()
        .find(|(index, ch)| *ch == '#' && text[..*index].ends_with([' ', '\t']))?
        .0;
    Some(text[..hash].trim_end_matches([' ', '\t']).len())
}
