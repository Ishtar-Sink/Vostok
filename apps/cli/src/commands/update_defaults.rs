//! Troca dos valores desligados de fábrica no config/tasks.yml instalado pelos ligados do pacote (SPEC-123, RF-03 a RF-05, RN-01).

use std::fs;

use anyhow::{Context, Result};

use crate::harness::Harness;

const TASKS_FILE: &str = "config/tasks.yml";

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
    let path = harness.root.join(TASKS_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let (swapped, lines) = swap_in(&content);
    if !lines.is_empty() {
        fs::write(&path, swapped)
            .with_context(|| format!("não foi possível gravar {}", path.display()))?;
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
