//! Leitura do mapa de contexto e medida do required e de cada mapa de skill contra o teto da saída
//! (SPEC-106 RF-26 a RF-28).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::context::{
    collect_files, file_text, header_text, is_any_item, is_blank_or_comment, is_map_item, map_item,
    map_key,
};
use crate::harness::Harness;
use crate::output_budget::OUTPUT_LIMIT;

/// Títulos que o `context load` imprime antes do required e do mapa de uma skill.
const REQUIRED_TITLE: &str = "Contexto obrigatório do harness";
const SKILL_TITLE: &str = "Contexto adicional";

pub(crate) enum MapEntry {
    Required(String),
    /// Skill e um caminho dela (`None` na linha que abre a entrada).
    Skill(String, Option<String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Block {
    Other,
    Required,
    Skills,
}

pub(crate) fn top_level_block(line: &str) -> Block {
    if line.starts_with("required:") {
        Block::Required
    } else if line.starts_with("skills:") {
        Block::Skills
    } else {
        Block::Other
    }
}

/// Linha que abre a entrada de uma skill: `^  [^ \t-][^:]*:`.
pub(crate) fn skill_heading(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("  ")?;
    let first = rest.chars().next()?;
    (!matches!(first, ' ' | '\t' | '-') && rest.contains(':')).then(|| map_key(rest))
}

pub(crate) fn map_entries(map: &str) -> Vec<MapEntry> {
    let mut block = Block::Other;
    let mut skill: Option<String> = None;
    let mut entries = Vec::new();
    for line in map.lines().filter(|line| !is_blank_or_comment(line)) {
        if !line.starts_with([' ', '\t']) {
            block = top_level_block(line);
            skill = None;
            continue;
        }
        match block {
            Block::Required if is_any_item(line) => {
                entries.push(MapEntry::Required(map_item(line)))
            }
            Block::Skills => {
                if let Some(name) = skill_heading(line) {
                    skill = Some(name.to_string());
                    entries.push(MapEntry::Skill(name.to_string(), None));
                } else if let Some(name) = skill.as_ref().filter(|_| is_map_item(line)) {
                    entries.push(MapEntry::Skill(name.clone(), Some(map_item(line))));
                }
            }
            _ => {}
        }
    }
    entries
}

#[derive(PartialEq, Eq)]
enum Target {
    Required,
    Skill(String),
}

impl Target {
    fn label(&self) -> String {
        match self {
            Target::Required => "o required".to_string(),
            Target::Skill(name) => format!("o mapa da skill {name}"),
        }
    }
}

/// Categoria ainda não gravada: o caminho relativo e o conteúdo que ela teria.
type Pending<'a> = Option<(&'a str, &'a str)>;

pub(crate) fn normalized(item: &str) -> &str {
    item.trim_start_matches("./").trim_end_matches('/')
}

/// Item do required que cobre item: o mesmo caminho ou uma pasta que o contém (SPEC-106 RF-27).
pub(crate) fn covering_required<'a>(required: &[&'a str], item: &str) -> Option<&'a str> {
    required
        .iter()
        .copied()
        .find(|req| *req == item || item.starts_with(&format!("{req}/")))
}

/// Arquivos de um item, relativos à raiz do harness; a categoria pendente entra mesmo sem existir.
fn files_of(root: &Path, item: &str, category: Pending) -> Vec<String> {
    let item = normalized(item);
    let path = root.join(item);
    let mut files = if path.is_file() {
        vec![item.to_string()]
    } else {
        let mut found = Vec::new();
        collect_files(&path, &mut found);
        found
            .iter()
            .filter_map(|file| file.strip_prefix(root).ok())
            .map(|file| file.to_string_lossy().replace('\\', "/"))
            .collect()
    };
    if let Some((pending, _)) = category {
        let inside = pending == item || pending.starts_with(&format!("{item}/"));
        if inside && !files.iter().any(|file| file == pending) {
            files.push(pending.to_string());
        }
    }
    files.sort_unstable();
    files
}

/// Itens de cada alvo, na ordem da primeira aparição, juntando as entradas da mesma skill.
fn targets(map: &str) -> Vec<(Target, Vec<String>)> {
    let mut list: Vec<(Target, Vec<String>)> = vec![(Target::Required, Vec::new())];
    for entry in map_entries(map) {
        let (target, item) = match entry {
            MapEntry::Required(item) => (Target::Required, Some(item)),
            MapEntry::Skill(name, item) => (Target::Skill(name), item),
        };
        let index = match list.iter().position(|(known, _)| *known == target) {
            Some(index) => index,
            None => {
                list.push((target, Vec::new()));
                list.len() - 1
            }
        };
        list[index].1.extend(item.filter(|item| !item.is_empty()));
    }
    list
}

fn size_of(harness: &Harness, target: &Target, items: &[String], category: Pending) -> usize {
    let root_text = harness.root.to_string_lossy();
    let title = match target {
        Target::Required => REQUIRED_TITLE,
        Target::Skill(_) => SKILL_TITLE,
    };
    let mut total = header_text(title, &root_text).chars().count();
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        for file in files_of(&harness.root, item, category) {
            if seen.contains(&file) {
                continue;
            }
            let content = match category {
                Some((pending, content)) if pending == file => content.to_string(),
                _ => {
                    String::from_utf8_lossy(&fs::read(harness.root.join(&file)).unwrap_or_default())
                        .into_owned()
                }
            };
            total += file_text(&file, &content).chars().count();
            seen.push(file);
        }
    }
    total
}

fn sizes(harness: &Harness, map: &str, category: Pending) -> Vec<(Target, usize)> {
    targets(map)
        .into_iter()
        .map(|(target, items)| {
            let size = size_of(harness, &target, &items, category);
            (target, size)
        })
        .collect()
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    out
}

fn limit_error(target: &Target, size: usize) -> String {
    let (n, limit) = (thousands(size), thousands(OUTPUT_LIMIT));
    match target {
        Target::Required => format!("Erro: o required soma {n} caracteres, acima do teto de {limit}. Tire do required um arquivo grande ou carregue-o só nas skills que usam."),
        Target::Skill(skill) => format!("Erro: o mapa da skill {skill} soma {n} caracteres, acima do teto de {limit}. Tire do mapa um arquivo grande ou mova parte dele para references/ lido sob demanda."),
    }
}

/// Erros (alvo acima do teto) e avisos (item de skill que o required já carrega) do mapa.
pub(crate) fn validate_problems(harness: &Harness, map: &str) -> (Vec<String>, Vec<String>) {
    let errors = sizes(harness, map, None)
        .iter()
        .filter(|(_, size)| *size > OUTPUT_LIMIT)
        .map(|(target, size)| limit_error(target, *size))
        .collect();
    let entries = map_entries(map);
    let required: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            MapEntry::Required(item) => Some(normalized(item)),
            MapEntry::Skill(..) => None,
        })
        .collect();
    let mut warnings = Vec::new();
    for entry in &entries {
        let MapEntry::Skill(skill, Some(item)) = entry else {
            continue;
        };
        let item = normalized(item);
        if let Some(req) = covering_required(&required, item) {
            warnings.push(format!(
                "Aviso: o item {item} da skill {skill} já está no required ({req})."
            ));
        }
    }
    (errors, warnings)
}

/// Recusa a mudança que deixaria um alvo acima do teto e maior do que era antes.
pub(crate) fn check_change(
    harness: &Harness,
    before: &str,
    after: &str,
    category: Pending,
) -> Result<()> {
    let previous = sizes(harness, before, None);
    for (target, size) in sizes(harness, after, category) {
        let old = previous
            .iter()
            .find(|(known, _)| *known == target)
            .map_or(0, |(_, size)| *size);
        if size > OUTPUT_LIMIT && size > old {
            bail!(
                "a mudança deixaria {} com {} caracteres, acima do teto de {}. Nada foi gravado: tire do mapa um arquivo grande ou mova parte dele para references/ lido sob demanda.",
                target.label(),
                thousands(size),
                thousands(OUTPUT_LIMIT)
            );
        }
    }
    Ok(())
}
