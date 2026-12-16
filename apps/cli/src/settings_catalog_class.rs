//! Nível, categorias e padrões de arquivo da classificação das Configurações, e o JSON dela (SPEC-117, RF-86, RF-87).

use serde_json::{json, Map, Value};

use crate::settings_catalog::CatalogEntry;
use crate::settings_catalog_table::{
    AGENTS, APPROVAL, CLASSES, CONDUCT, CONTEXT, DOCUMENTS, EVIDENCE, EXECUTION, FORMATS,
    HARNESS_FOLDERS, LOOPS, MEMORY, MEMORY_FORMAT, MODELS, NUMBERING, PANEL, REVIEWERS, REVIEWS,
    SKILLS, SPECS, TASKS, THEME,
};

/// Nível de uma chave: o que se muda no dia a dia ou o que só interessa a quem mexe no formato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Essential,
    Advanced,
}

impl Level {
    /// Nome do nível no JSON do painel.
    pub fn name(self) -> &'static str {
        match self {
            Level::Essential => "essencial",
            Level::Advanced => "avancado",
        }
    }
}

/// Uma categoria das Configurações: o nome, a âncora do endereço e o resumo da lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    pub name: &'static str,
    pub anchor: &'static str,
    pub summary: &'static str,
}

const fn category(name: &'static str, anchor: &'static str, summary: &'static str) -> Category {
    Category {
        name,
        anchor,
        summary,
    }
}

/// As nove categorias, na ordem da tela.
pub const CATEGORIES: [Category; 9] = [
    category(PANEL, "painel", "Porta, ferramenta de IA"),
    category(AGENTS, "agentes", "Modelos, subagentes, turnos"),
    category(REVIEWS, "revisoes", "Liga e desliga, rodadas"),
    category(CONDUCT, "conducao", "Aval, push, release"),
    category(EXECUTION, "execucao", "Falhas, regressão, build"),
    category(EVIDENCE, "evidencias", "Conferência, cópia"),
    category(DOCUMENTS, "documentos", "Marca, cores, mídia"),
    category(MEMORY, "memoria", "Contexto, busca"),
    category(FORMATS, "formato", "Pastas, IDs, status, seções"),
];

/// Categoria e subgrupo, por arquivo, das chaves que o catálogo não conhece. A categoria é a da primeira chave
/// do arquivo no catálogo, porque é nela que o painel abre `#<arquivo>`.
const FILE_DEFAULTS: [(&str, &str, &str); 12] = [
    ("main.yml", FORMATS, HARNESS_FOLDERS),
    ("specs.yml", FORMATS, SPECS),
    ("tasks.yml", FORMATS, TASKS),
    ("documents.yml", DOCUMENTS, THEME),
    ("autonomy.yml", CONDUCT, APPROVAL),
    ("reviews.yml", REVIEWS, REVIEWERS),
    ("loops.yml", CONDUCT, LOOPS),
    ("models.yml", AGENTS, MODELS),
    ("memory.yml", MEMORY, MEMORY_FORMAT),
    ("context.yml", MEMORY, CONTEXT),
    ("skills.yml", FORMATS, SKILLS),
    ("sequences.yml", PANEL, NUMBERING),
];

/// Categoria e subgrupo padrão das chaves de `file` fora do catálogo; `None` fora dos 12 arquivos.
pub fn file_default(file: &str) -> Option<(&'static str, &'static str)> {
    FILE_DEFAULTS
        .iter()
        .find(|(name, _, _)| *name == file)
        .map(|(_, category, subgroup)| (*category, *subgroup))
}

/// As entradas do catálogo com a categoria, o nível e o subgrupo da tabela; sem linha na tabela, a entrada
/// segue sem categoria.
pub(crate) fn classify(entries: &[CatalogEntry]) -> Vec<CatalogEntry> {
    entries
        .iter()
        .map(
            |entry| match CLASSES.iter().find(|class| class.key == entry.key) {
                Some(class) => CatalogEntry {
                    category: class.category,
                    level: class.level,
                    subgroup: class.subgroup,
                    ..*entry
                },
                None => *entry,
            },
        )
        .collect()
}

/// `categorias` do `GET /api/configuracoes`.
pub fn categories_json() -> Value {
    let categories: Vec<Value> = CATEGORIES
        .iter()
        .map(|category| json!({"nome": category.name, "ancora": category.anchor, "resumo": category.summary}))
        .collect();
    json!(categories)
}

fn insert(object: &mut Map<String, Value>, category: &str, level: Level, subgroup: Option<&str>) {
    object.insert("categoria".into(), json!(category));
    object.insert("nivel".into(), json!(level.name()));
    object.insert("subgrupo".into(), json!(subgroup));
}

/// `categoria`, `nivel` e `subgrupo` de uma chave do catálogo.
pub fn insert_entry(object: &mut Map<String, Value>, entry: &CatalogEntry) {
    insert(object, entry.category, entry.level, entry.subgroup);
}

/// `categoria`, `nivel` e `subgrupo` de uma chave de `file` fora do catálogo: sempre avançada, no padrão do arquivo.
pub fn insert_unknown(object: &mut Map<String, Value>, file: &str) {
    let (category, subgroup) = file_default(file).unwrap_or_default();
    insert(object, category, Level::Advanced, Some(subgroup));
}
