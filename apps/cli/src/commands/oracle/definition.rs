//! Oráculo de cada evidência e validação do subitem `Oráculo` (SPEC-110).

use std::path::{Path, PathBuf};

use crate::commands::evidence_tests::{blocks_of, TESTS_FIELD};
use crate::commands::task::{parse_evidence_entries, EvidenceEntry, EvidenceKinds};
use crate::support::{evidence_subitem, frontmatter_lines, sha256_hex, snippets_of, unsearchable};

pub(crate) const ORACLE_FIELD: &str = "Oráculo";
const SNIPPET_FIELD: &str = "Trecho";
const FAILURE_FIELD: &str = "Falha";
const MARK_LINE: &str = "oracle: 1";
const COMPANION_SUFFIX: &str = ".estrutura.yml";
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
const VIDEO_EXTENSIONS: [&str; 3] = ["mp4", "webm", "mov"];

/// Quem decide se a evidência comprova a tarefa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Oracle {
    Testes,
    Texto,
    Estrutura,
    Humano,
}

impl Oracle {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Oracle::Testes => "testes",
            Oracle::Texto => "texto",
            Oracle::Estrutura => "estrutura",
            Oracle::Humano => "humano",
        }
    }
}

/// Natureza da evidência, que define o oráculo padrão e os aceitos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Testes,
    Manual,
    Video,
    Image,
    Text,
}

impl Class {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Class::Testes => "testes",
            Class::Manual => "manual",
            Class::Video => "vídeo",
            Class::Image => "print",
            Class::Text => "texto",
        }
    }

    fn accepted(self) -> &'static [Oracle] {
        match self {
            Class::Testes => &[],
            Class::Manual | Class::Video => &[Oracle::Humano],
            Class::Image => &[Oracle::Estrutura, Oracle::Humano],
            Class::Text => &[Oracle::Texto, Oracle::Humano],
        }
    }
}

/// Quais evidências a validação confere: as com `Oráculo` declarado, as sem ele ou todas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Declared,
    Implicit,
    All,
}

fn extension_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// O arquivo é texto em que o `Trecho` e a `Falha` podem ser buscados.
pub(crate) fn is_searchable_file(name: &str) -> bool {
    let extension = extension_of(name);
    !IMAGE_EXTENSIONS.contains(&extension.as_str())
        && !VIDEO_EXTENSIONS.contains(&extension.as_str())
}

pub(in crate::commands) fn class_of(entry: &EvidenceEntry, kinds: &EvidenceKinds) -> Class {
    let extension = extension_of(&entry.name);
    if entry.fields.contains_key(TESTS_FIELD) {
        Class::Testes
    } else if entry.kind == kinds.manual {
        Class::Manual
    } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        Class::Video
    } else if IMAGE_EXTENSIONS.contains(&extension.as_str()) || entry.kind == kinds.print {
        Class::Image
    } else {
        Class::Text
    }
}

/// Oráculo sem o subitem.
pub(crate) fn default_of(class: Class, has_companion: bool) -> Oracle {
    match class {
        Class::Testes => Oracle::Testes,
        Class::Text => Oracle::Texto,
        Class::Image if has_companion => Oracle::Estrutura,
        _ => Oracle::Humano,
    }
}

/// Oráculo da evidência; o erro traz os valores que o subitem aceita nela.
pub(crate) fn oracle_of(
    entry: &EvidenceEntry,
    class: Class,
    has_companion: bool,
) -> Result<Oracle, String> {
    match entry.fields.get(ORACLE_FIELD) {
        Some(value) if class != Class::Testes => declared(class, value),
        _ => Ok(default_of(class, has_companion)),
    }
}

fn declared(class: Class, value: &str) -> Result<Oracle, String> {
    let accepted = class.accepted();
    accepted
        .iter()
        .copied()
        .find(|oracle| oracle.name() == value.trim())
        .ok_or_else(|| {
            let names: Vec<&str> = accepted.iter().map(|oracle| oracle.name()).collect();
            names.join(" ou ")
        })
}

pub(crate) fn companion_name(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{stem}{COMPANION_SUFFIX}")
}

pub(crate) fn companion_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(companion_name(name))
}

/// Hash do que a evidência declara e muda o veredicto.
pub(crate) fn hash(entry: &EvidenceEntry) -> String {
    let field = |name: &str| entry.fields.get(name);
    let declared = serde_json::json!([
        entry.kind,
        entry.name,
        field(ORACLE_FIELD),
        field(TESTS_FIELD),
        field(SNIPPET_FIELD),
        field(FAILURE_FIELD),
    ]);
    sha256_hex(declared.to_string().as_bytes())
}

/// A tarefa segue as recusas do oráculo.
pub(crate) fn is_marked(content: &str) -> bool {
    frontmatter_lines(content).is_some_and(|lines| lines.contains(&MARK_LINE))
}

/// Problemas do `Oráculo` nas evidências do texto de "Evidências".
pub(in crate::commands) fn errors(
    text: &str,
    section: &str,
    kinds: &EvidenceKinds,
    scope: Scope,
) -> Vec<String> {
    blocks_of(text)
        .iter()
        .flat_map(|block| {
            block_problems(block, kinds, scope)
                .into_iter()
                .map(move |problem| format!("'{section}' com {problem}: {}", block[0]))
        })
        .collect()
}

fn block_problems(block: &[&str], kinds: &EvidenceKinds, scope: Scope) -> Vec<String> {
    let entries = parse_evidence_entries(&block.join("\n"), &kinds.from_verify);
    let Some(entry) = entries.first() else {
        return Vec::new();
    };
    let class = class_of(entry, kinds);
    let declarations = block
        .iter()
        .filter_map(|line| evidence_subitem(line))
        .filter(|(field, _)| *field == ORACLE_FIELD)
        .count();
    if declarations == 0 {
        // sem arquivo ainda não há acompanhante: só o texto é cobrável no detalhamento
        let implicit = scope != Scope::Declared && class == Class::Text;
        return implicit
            .then(|| search_problem(entry, Oracle::Texto))
            .flatten()
            .into_iter()
            .collect();
    }
    if scope == Scope::Implicit {
        return Vec::new();
    }
    declared_problems(entry, class, declarations)
}

fn declared_problems(entry: &EvidenceEntry, class: Class, declarations: usize) -> Vec<String> {
    if class == Class::Testes {
        return vec![format!(
            "'{ORACLE_FIELD}' junto de '{TESTS_FIELD}' (tire um dos dois)"
        )];
    }
    let mut problems = Vec::new();
    if declarations > 1 {
        problems.push(format!("'{ORACLE_FIELD}' repetido na mesma evidência"));
    }
    match oracle_of(entry, class, false) {
        Err(accepted) => problems.push(format!(
            "'{ORACLE_FIELD}' fora do formato (use: {accepted})"
        )),
        Ok(oracle) => problems.extend(search_problem(entry, oracle)),
    }
    problems
}

/// `texto` e `estrutura` precisam de um texto do `Trecho` que dê para buscar.
fn search_problem(entry: &EvidenceEntry, oracle: Oracle) -> Option<String> {
    if !matches!(oracle, Oracle::Texto | Oracle::Estrutura) {
        return None;
    }
    let trecho = entry.fields.get(SNIPPET_FIELD).map_or("", String::as_str);
    let searchable = snippets_of(trecho)
        .iter()
        .any(|text| unsearchable(text).is_empty());
    (!searchable).then(|| {
        format!(
            "oráculo {} sem texto que dê para buscar no '{SNIPPET_FIELD}' (cite entre crases)",
            oracle.name()
        )
    })
}
