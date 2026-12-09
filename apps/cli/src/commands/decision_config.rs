//! Leitura de `config/autonomy.yml` para as decisões: checagens exigidas e efeitos externos ligados.

use std::fs;

use crate::harness::Harness;

const DEFAULT_CHECKS: [&str; 6] = ["C1", "C2", "C3", "C4", "C5", "C6"];
const DEFAULT_EFFECTS: [&str; 5] = ["push", "tag", "release", "issue_comment", "issue_close"];

/// Chaves e valores recuados logo abaixo de `<group>:` em `config/autonomy.yml`.
fn group_entries(harness: &Harness, group: &str) -> Option<Vec<(String, String)>> {
    let content = fs::read_to_string(harness.config_file("autonomy.yml")).ok()?;
    let header = format!("{group}:");
    let entries = content
        .lines()
        .skip_while(|line| line.trim_end() != header)
        .skip(1)
        .take_while(|line| {
            line.starts_with(' ') || line.trim().is_empty() || line.trim_start().starts_with('#')
        })
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.trim().split_once(':'))
        .map(|(name, value)| {
            let value = value.split('#').next().unwrap_or_default().trim();
            (name.trim().to_string(), value.to_string())
        })
        .collect();
    Some(entries)
}

pub(super) fn required_checks(harness: &Harness) -> Vec<String> {
    match group_entries(harness, "checks") {
        Some(entries) if !entries.is_empty() => entries.into_iter().map(|(name, _)| name).collect(),
        _ => DEFAULT_CHECKS.iter().map(|name| name.to_string()).collect(),
    }
}

pub(super) fn external_effects(harness: &Harness) -> Vec<(String, bool)> {
    match group_entries(harness, "external_effects") {
        Some(entries) => entries
            .into_iter()
            .map(|(name, value)| (name, value == "true"))
            .collect(),
        None => DEFAULT_EFFECTS
            .iter()
            .map(|name| (name.to_string(), false))
            .collect(),
    }
}
