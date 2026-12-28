//! Busca do `Trecho` e da `Falha` no log e no diff.

use super::verdict::Item;
use crate::support::{find_lines, snippets_of, unsearchable};

pub(crate) const TRECHO: &str = "Trecho";
pub(crate) const FALHA: &str = "Falha";
const FILE_HEADER: &str = "diff --git";
const HUNK: &str = "@@";
const ADDED: char = '+';
const COMMAND_PREFIX: &str = "$ ";

/// Linhas do cabeçalho do log, até a primeira em branco: o comando pode ocupar várias.
fn header_length(log: &str) -> usize {
    if !log.starts_with(COMMAND_PREFIX) {
        return 0;
    }
    let lines = || log.split('\n');
    lines()
        .position(|line| line.trim().is_empty())
        .unwrap_or_else(|| lines().count())
}

pub(crate) fn header(log: &str) -> impl Iterator<Item = &str> {
    log.lines().take(header_length(log))
}

/// Log com o cabeçalho em branco, para a busca não olhar o comando sem mudar o número das linhas.
pub(crate) fn without_header(log: &str) -> String {
    let skipped = header_length(log);
    log.split('\n')
        .enumerate()
        .map(|(index, line)| if index < skipped { "" } else { line })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Um item por texto buscável; o `Trecho` passa quando aparece e a `Falha`, quando não aparece.
pub(crate) fn items(log: &str, trecho: &str, falha: &str) -> Vec<Item> {
    let mut items = Vec::new();
    for (field, value) in [(TRECHO, trecho), (FALHA, falha)] {
        for text in snippets_of(value) {
            if !unsearchable(&text).is_empty() {
                continue;
            }
            let line = find_lines(log, &text).first().map(|index| index + 1);
            items.push(Item {
                campo: field,
                texto: text,
                passou: line.is_some() == (field == TRECHO),
                linha: line,
            });
        }
    }
    items
}

/// Mensagem do item que reprova.
pub(crate) fn problem(item: &Item) -> Option<String> {
    if item.passou {
        return None;
    }
    let text = &item.texto;
    Some(match item.linha {
        Some(line) => format!("a Falha apareceu na linha {line}: `{text}`."),
        None => format!("o Trecho não apareceu: `{text}`."),
    })
}

/// Só as linhas acrescentadas do diff, sem o `+`; as outras ficam vazias para o número da linha
/// continuar o do arquivo.
pub(crate) fn added_lines(diff: &str) -> String {
    let mut in_hunk = false;
    diff.split('\n')
        .map(|line| {
            if line.starts_with(FILE_HEADER) {
                in_hunk = false;
            } else if line.starts_with(HUNK) {
                in_hunk = true;
            } else if in_hunk {
                return line.strip_prefix(ADDED).unwrap_or_default();
            }
            ""
        })
        .collect::<Vec<_>>()
        .join("\n")
}
