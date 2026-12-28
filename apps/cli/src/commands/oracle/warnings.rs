//! Busca que só avisa: o `Trecho` ou a `Falha` que a saída não mostra, sem recusar.

use std::fs;
use std::path::Path;

use super::definition::is_searchable_file;
use crate::commands::task::{evidence_id, EvidenceEntry};
use crate::support::{containing_line, find_lines, snippets_of, unsearchable};

/// Quais subitens a busca olha: o `Trecho` e a `Falha` na saída nova, ou só a `Falha` na saída
/// gravada antes da mudança.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Which {
    TrechoAndFalha,
    FalhaOnly,
}

/// Linhas de aviso da busca do `Trecho` e da `Falha` no texto de cada evidência de `dir`. Prints,
/// binários e arquivos ausentes ficam de fora; nunca recusa.
pub(crate) fn snippet_warnings(
    entries: &[EvidenceEntry],
    dir: &Path,
    which: Which,
    print: &str,
) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Ok(log) = fs::read_to_string(dir.join(&entry.name)) else {
            continue;
        };
        if entry.kind == print || !is_searchable_file(&entry.name) {
            continue;
        }
        let mut found = Vec::new();
        for (field, is_trecho) in [("Trecho", true), ("Falha", false)] {
            if is_trecho && which == Which::FalhaOnly {
                continue;
            }
            for text in entry
                .fields
                .get(field)
                .map(|v| snippets_of(v))
                .unwrap_or_default()
            {
                let reason = unsearchable(&text);
                let matches = !find_lines(&log, &text).is_empty();
                if !reason.is_empty() {
                    if which == Which::TrechoAndFalha {
                        found.push(format!("- {field} não dá para buscar: `{text}` ({reason})"));
                    }
                } else if is_trecho && !matches {
                    found.push(match containing_line(&log, &text) {
                        Some((index, line)) => {
                            let shown: String = line.chars().take(80).collect();
                            format!("- Trecho não apareceu: `{text}`; aparece só dentro de um texto maior na linha {} (`{shown}`); use `{text}...` ou o texto com o valor", index + 1)
                        }
                        None => format!("- Trecho não apareceu: `{text}`"),
                    });
                } else if !is_trecho && matches {
                    found.push(match which {
                        Which::TrechoAndFalha => format!("- Falha apareceu: `{text}`"),
                        Which::FalhaOnly => format!("- `{text}`"),
                    });
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        lines.push(match which {
            Which::TrechoAndFalha => {
                format!("Trecho e Falha de {} {}:", evidence_id(index), entry.name)
            }
            Which::FalhaOnly => format!(
                "Falha que já aparece no baseline de {} {}:",
                evidence_id(index),
                entry.name
            ),
        });
        lines.extend(found);
    }
    lines
}
