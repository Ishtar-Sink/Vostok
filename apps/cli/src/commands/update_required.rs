//! Listas que o vostok update garante nas configurações instaladas: a troca do item context do required pelos arquivos da pasta (RF-02) e os itens exigidos (RF-25, RF-08).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::harness::Harness;
use crate::manifest;
use crate::support::config_list;

const CONTEXT_FILE: &str = "config/context.yml";
const CONTEXT_ITEM: &str = "context";

/// Itens que o contexto obrigatório precisa ter desde a v0.2.0 (RF-25).
const REQUIRED_CONTEXT: &[&str] = &["personas/coordenador.md"];

/// Itens de lista (arquivo, chave, item) que o binário exige nas listas já instaladas (RF-08).
const REQUIRED_LIST_ITEMS: &[(&str, &str, &str)] = &[
    ("config/tasks.yml", "evidence_fields", "Título"),
    ("config/tasks.yml", "evidence_optional_fields", "Espera"),
    ("config/tasks.yml", "evidence_optional_fields", "Como"),
    ("config/tasks.yml", "evidence_optional_fields", "Mostra"),
    ("config/tasks.yml", "evidence_optional_fields", "Cobre"),
    ("config/tasks.yml", "evidence_optional_fields", "Onde olhar"),
    ("config/tasks.yml", "evidence_optional_fields", "Reproduzir"),
];

#[derive(Debug, Default)]
pub(crate) struct ListChanges {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

/// Troca o item `context` do `required` e garante os itens exigidos, com os rótulos da saída.
pub(crate) fn ensure_required(harness: &Harness) -> Result<ListChanges> {
    let mut changes = migrate_context_item(harness)?;
    let added = ensure_list_items(harness, CONTEXT_FILE, "required", REQUIRED_CONTEXT)?;
    changes.added.extend(
        added
            .into_iter()
            .map(|item| format!("{CONTEXT_FILE}: required.{item}")),
    );
    for (file, key, item) in REQUIRED_LIST_ITEMS {
        let added = ensure_list_items(harness, file, key, &[item])?;
        changes.added.extend(
            added
                .into_iter()
                .map(|item| format!("{file}: {key}: {item}")),
        );
    }
    Ok(changes)
}

/// Troca o item `context` do `required` pelos arquivos da pasta; sem o item, nada muda (CB-09).
fn migrate_context_item(harness: &Harness) -> Result<ListChanges> {
    let path = harness.root.join(CONTEXT_FILE);
    let Ok(content) = fs::read_to_string(&path) else {
        return Ok(ListChanges::default());
    };
    let current = config_list(&path, "required").unwrap_or_default();
    if !current.iter().any(|item| is_context_item(item)) {
        return Ok(ListChanges::default());
    }
    let files: Vec<String> = context_files(harness)?
        .into_iter()
        .filter(|file| !current.contains(file))
        .collect();
    let replaced = replace_context_item(&content, &files);
    if replaced != content {
        write(&path, replaced.as_bytes())?;
    }
    Ok(ListChanges {
        added: files
            .iter()
            .map(|file| format!("{CONTEXT_FILE}: required.{file}"))
            .collect(),
        removed: vec![format!("{CONTEXT_FILE}: required.{CONTEXT_ITEM}")],
    })
}

fn is_context_item(item: &str) -> bool {
    item.trim_start_matches("./").trim_end_matches('/') == CONTEXT_ITEM
}

/// Arquivos da pasta `context/` e das subpastas, sem os ocultos e sem o catálogo, em ordem.
fn context_files(harness: &Harness) -> Result<Vec<String>> {
    let catalog = manifest::catalog_path(harness)?;
    let mut found = Vec::new();
    collect_files(&harness.root.join(CONTEXT_ITEM), &mut found);
    let mut files: Vec<String> = found
        .iter()
        .filter_map(|file| file.strip_prefix(&harness.root).ok())
        .map(|file| file.to_string_lossy().replace('\\', "/"))
        .filter(|file| *file != catalog)
        .collect();
    files.sort_unstable();
    Ok(files)
}

fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_files(&entry.path(), files);
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
}

/// Troca, dentro do bloco `required:`, a linha do item `context` por uma linha por arquivo, com o
/// mesmo recuo; as demais linhas, inclusive comentários, ficam iguais.
fn replace_context_item(content: &str, files: &[String]) -> String {
    let mut out = Vec::new();
    let mut in_required = false;
    for line in content.lines() {
        let top_level = !line.is_empty() && !line.starts_with([' ', '\t', '#']);
        if top_level {
            in_required = line.trim_end() == "required:";
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        let item = line
            .trim_start()
            .strip_prefix("- ")
            .map(|item| item.split(" #").next().unwrap_or("").trim());
        if in_required && !top_level && item.is_some_and(is_context_item) {
            out.extend(files.iter().map(|file| format!("{indent}- {file}")));
            continue;
        }
        out.push(line.to_string());
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// Acrescenta no fim da lista `key` do arquivo os itens que faltam e devolve os acrescentados.
/// Arquivo ou lista ausente não é tratado aqui: o `merge_keys` cria a chave.
fn ensure_list_items(
    harness: &Harness,
    file: &str,
    key: &str,
    items: &[&str],
) -> Result<Vec<String>> {
    let path = harness.root.join(file);
    let Ok(content) = fs::read_to_string(&path) else {
        return Ok(Vec::new());
    };
    let current = config_list(&path, key).unwrap_or_default();
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let header_line = format!("{key}:");
    let empty_line = format!("{key}: []");
    let mut added = Vec::new();
    for item in items {
        if current.iter().any(|existing| existing == item) {
            continue;
        }
        let Some(header) = lines
            .iter()
            .position(|line| line.trim_end() == header_line || line.trim_end() == empty_line)
        else {
            continue;
        };
        if lines[header].trim_end() == empty_line {
            lines[header] = header_line.clone();
        }
        let mut insert_at = header + 1;
        for (offset, line) in lines.iter().enumerate().skip(header + 1) {
            let trimmed = line.trim_start();
            if trimmed.starts_with("- ") {
                insert_at = offset + 1;
            } else if !line.is_empty() && !line.starts_with(' ') && !trimmed.starts_with('#') {
                break;
            }
        }
        lines.insert(insert_at, format!("  - {item}"));
        added.push(item.to_string());
    }
    if added.is_empty() {
        return Ok(added);
    }
    let mut merged = lines.join("\n");
    merged.push('\n');
    write(&path, merged.as_bytes())?;
    Ok(added)
}

fn write(path: &Path, content: &[u8]) -> Result<()> {
    fs::write(path, content).with_context(|| format!("não foi possível gravar {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn context_files_skip_the_catalog_and_a_missing_glossary() {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::create_dir_all(dir.path().join("context")).unwrap();
        fs::write(
            dir.path().join("config/skills.yml"),
            "catalog: ./context/skill-catalog.md\n",
        )
        .unwrap();
        fs::write(dir.path().join("context/skill-catalog.md"), "# Catálogo\n").unwrap();
        fs::write(dir.path().join("context/dominio.md"), "# Domínio\n").unwrap();
        let harness = Harness {
            root: dir.path().to_path_buf(),
        };
        assert_eq!(context_files(&harness).unwrap(), ["context/dominio.md"]);
    }

    #[test]
    fn replace_context_item_keeps_comments_and_other_items() {
        let content =
            "required:\n  - context\n  # x\n  - rules/agent\n\nskills:\n  a:\n    - context\n";
        let files = ["context/a.md".to_string(), "context/b.md".to_string()];
        assert_eq!(
            replace_context_item(content, &files),
            "required:\n  - context/a.md\n  - context/b.md\n  # x\n  - rules/agent\n\nskills:\n  a:\n    - context\n"
        );
    }

    #[test]
    fn replace_context_item_drops_the_item_without_files() {
        let content = "required:\n  - context\n  - rules/agent\n";
        assert_eq!(
            replace_context_item(content, &[]),
            "required:\n  - rules/agent\n"
        );
    }
}
