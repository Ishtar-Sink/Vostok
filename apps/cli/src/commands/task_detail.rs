//! Detalhamento das tarefas por dependências (SPEC-109).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::Result;

use super::task::{id_list, is_task_folder, layout, status_of, task_entries, task_id_of};
use super::task_cancel::{cancelled_status, is_closed};
use crate::harness::Harness;
use crate::support::{config_get, template_leftovers};

const DETAIL_BY_DEPENDENCY: &str = "detail_by_dependency";

/// Variáveis `#{NOME}` da linha, na ordem, sem as precedidas de crase (a regra de `has_leftover`).
pub(crate) fn placeholder_variables(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(offset) = line[index..].find("#{") {
        let start = index + offset;
        let name: String = line[start + 2..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        let closes = line[start + 2 + name.len()..].starts_with('}');
        if !name.is_empty() && closes && (start == 0 || bytes[start - 1] != b'`') {
            found.push(format!("#{{{name}}}"));
        }
        index = start + 2;
    }
    found
}

/// Verdadeiro quando toda linha não vazia do texto é exatamente uma variável `#{TASK_...}`.
pub(crate) fn is_placeholder_body(text: &str) -> bool {
    let mut any = false;
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let variables = placeholder_variables(line);
        if variables.len() != 1 || variables[0] != line || !line.starts_with("#{TASK_") {
            return false;
        }
        any = true;
    }
    any
}

/// Chave ausente vale falso: o projeto ainda não rodou o `vostok update` desta versão.
pub(crate) fn detail_by_dependency(harness: &Harness) -> bool {
    config_get(&harness.config_file("tasks.yml"), DETAIL_BY_DEPENDENCY)
        .map(|value| value == "true")
        .unwrap_or(false)
}

/// Texto que o detalhamento preenche: os arquivos de execução e de descrição, sem o estado.
fn detail_text(file: &Path) -> String {
    if !is_task_folder(file) {
        return fs::read_to_string(file).unwrap_or_default();
    }
    let names = layout();
    [
        &names.execution,
        &names.verification,
        &names.criteria,
        &names.executive,
        &names.technical,
    ]
    .iter()
    .map(|name| fs::read_to_string(file.join(name)).unwrap_or_default())
    .collect::<Vec<_>>()
    .join("\n")
}

/// Tarefa pendente que ainda tem variáveis do template sem preencher.
pub(crate) fn is_to_detail(file: &Path, pending: &str) -> bool {
    status_of(file) == pending && !template_leftovers(&detail_text(file)).is_empty()
}

/// Dependências da tarefa ainda não fechadas, com o status de cada uma.
pub(crate) fn open_dependencies(
    dir: &Path,
    file: &Path,
    harness: &Harness,
) -> Vec<(String, String)> {
    let config = harness.config_file("tasks.yml");
    let done = config_get(&config, "status.done").unwrap_or_default();
    let cancelled = cancelled_status(harness);
    id_list(file, "depends_on")
        .into_iter()
        .filter_map(|id| {
            let folder = dir.join(&id);
            let single = dir.join(format!("{id}.md"));
            let path = if folder.exists() { folder } else { single };
            let status = status_of(&path);
            (!is_closed(&status, &done, &cancelled)).then_some((id, status))
        })
        .collect()
}

/// Tarefas a detalhar que esperam dependências abertas: ficam fora da aprovação do plano.
pub(crate) fn waiting_detail(harness: &Harness, dir: &Path) -> Result<HashSet<String>> {
    if !detail_by_dependency(harness) || !dir.is_dir() {
        return Ok(HashSet::new());
    }
    let pending = config_get(&harness.config_file("tasks.yml"), "status.pending")?;
    Ok(task_entries(dir)?
        .into_iter()
        .filter(|file| {
            is_to_detail(file, &pending) && !open_dependencies(dir, file, harness).is_empty()
        })
        .map(|file| task_id_of(&file))
        .collect())
}
