//! Limpeza do vostok update nas configurações: itens de mapa de skill que o required já carrega (SPEC-122) e chaves obsoletas (SPEC-114).

use std::fs;

use anyhow::{Context, Result};

use super::context::{is_blank_or_comment, is_map_item, map_item};
use super::rules_budget::{
    covering_required, map_entries, normalized, skill_heading, top_level_block, Block, MapEntry,
};
use super::update_required::ListChanges;
use crate::harness::Harness;

const CONTEXT_FILE: &str = "config/context.yml";

/// Chaves retiradas das configurações instaladas, por arquivo: as da comunicação pelo painel, que
/// saíram na 0.5.0 (RF-23), e os mapas das skills de sugestão trocadas pela suggest-harness (SPEC-114).
pub(crate) const OBSOLETE_KEYS: &[(&str, &str)] = &[
    ("config/main.yml", "paths.requests"),
    ("config/main.yml", "paths.questions"),
    ("config/main.yml", "paths.approvals"),
    ("config/main.yml", "approval_lock"),
    ("config/main.yml", "folders"),
    ("config/main.yml", "request_dispatch"),
    ("config/main.yml", "toast_dismiss_seconds"),
    ("config/main.yml", "request_note_warning_minutes"),
    ("config/tasks.yml", "manual_attachment_max_mb"),
    (CONTEXT_FILE, "skills.suggest-harness-improvement"),
    (CONTEXT_FILE, "skills.suggest-harness-feature"),
];

#[derive(Debug, PartialEq)]
struct Cleanup {
    content: String,
    removed: Vec<String>,
}

/// Tira do `config/context.yml` os itens de mapa cobertos pelo required; grava só com remoção.
pub(crate) fn drop_required_items(harness: &Harness) -> Result<ListChanges> {
    let path = harness.root.join(CONTEXT_FILE);
    let Ok(content) = fs::read_to_string(&path) else {
        return Ok(ListChanges::default());
    };
    let Some(cleanup) = drop_covered_items(&content) else {
        return Ok(ListChanges::default());
    };
    fs::write(&path, cleanup.content)
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    Ok(ListChanges {
        added: Vec::new(),
        removed: cleanup.removed,
    })
}

/// Percorre o arquivo como o `map_entries` e tira as linhas de item de skill cobertas pelo
/// required, mantendo as demais, inclusive os comentários e a chave do mapa que ficar vazio.
fn drop_covered_items(content: &str) -> Option<Cleanup> {
    let entries = map_entries(content);
    let required: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            MapEntry::Required(item) => Some(normalized(item)),
            MapEntry::Skill(..) => None,
        })
        .collect();
    let mut block = Block::Other;
    let mut skill: Option<&str> = None;
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    for line in content.lines() {
        if !is_blank_or_comment(line) && !line.starts_with([' ', '\t']) {
            block = top_level_block(line);
            skill = None;
        } else if !is_blank_or_comment(line) && matches!(block, Block::Skills) {
            if let Some(name) = skill_heading(line) {
                skill = Some(name);
            } else if let Some(label) = skill.and_then(|name| covered_label(line, name, &required))
            {
                removed.push(label);
                continue;
            }
        }
        kept.push(line);
    }
    if removed.is_empty() {
        return None;
    }
    let mut text = kept.join("\n");
    text.push('\n');
    Some(Cleanup {
        content: text,
        removed,
    })
}

fn covered_label(line: &str, skill: &str, required: &[&str]) -> Option<String> {
    if !is_map_item(line) {
        return None;
    }
    let value = map_item(line);
    let item = normalized(&value);
    covering_required(required, item)?;
    Some(format!("{CONTEXT_FILE}: skills.{skill}.{item}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn rf03_dedup_drops_only_the_covered_items() {
        let content = "required:\n  - context/glossario.md\n  - rules/agent\n\nskills:\n  a:\n    # nota\n    - rules/agent/writing.md\n    - rules/agent-extra.md\n    - ./context/glossario.md # fixo\n    - config/tasks.yml\n  b:\n    - rules/agent/writing.md\n  c:\n    - config/specs.yml\n";
        let expected = "required:\n  - context/glossario.md\n  - rules/agent\n\nskills:\n  a:\n    # nota\n    - rules/agent-extra.md\n    - config/tasks.yml\n  b:\n  c:\n    - config/specs.yml\n";
        assert_eq!(
            drop_covered_items(content),
            Some(Cleanup {
                content: expected.to_string(),
                removed: vec![
                    "config/context.yml: skills.a.rules/agent/writing.md".to_string(),
                    "config/context.yml: skills.a.context/glossario.md".to_string(),
                    "config/context.yml: skills.b.rules/agent/writing.md".to_string(),
                ],
            })
        );
    }

    #[test]
    fn cb05_dedup_without_covered_items_returns_none() {
        assert_eq!(
            drop_covered_items(
                "required:\n  - rules/agent\n\nskills:\n  c:\n    - config/specs.yml\n"
            ),
            None
        );
    }

    #[test]
    fn ct06_dedup_without_the_context_file_changes_nothing() {
        let dir = TempDir::new().unwrap();
        let harness = Harness {
            root: dir.path().to_path_buf(),
        };
        let changes = drop_required_items(&harness).unwrap();
        assert!(changes.added.is_empty() && changes.removed.is_empty());
        assert!(!dir.path().join(CONTEXT_FILE).exists());
    }
}
