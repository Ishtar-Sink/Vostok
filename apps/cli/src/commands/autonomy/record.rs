//! Registro comum do aval nos quatro níveis: o bloco `autonomy`, a leitura e a escrita.

use anyhow::{bail, Result};

use crate::commands::quick::task_ref;
use crate::commands::story::content::plain_words;
use crate::support::{yaml_escape, yaml_unescape};

/// Chave do bloco do aval no front-matter da spec e no `estado.yml` do projeto e da tarefa.
pub const BLOCK_KEY: &str = "autonomy";
const NULL: &str = "null";
const REQUIRED_KEYS: [&str; 3] = ["desde", "ate", "data"];
const KNOWN_KEYS: [&str; 12] = [
    "nivel",
    "id",
    "desde",
    "ate",
    "pai",
    "projeto",
    "plano",
    "regra",
    "motivo",
    "data",
    "revogado",
    "revogado_motivo",
];

/// Nível do item com aval, pelos `kind` de `config/hierarchy.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Project,
    Spec,
    Story,
    Task,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Project => "project",
            Level::Spec => "spec",
            Level::Story => "story",
            Level::Task => "task",
        }
    }

    pub fn from_kind(kind: &str) -> Option<Level> {
        match kind {
            "project" => Some(Level::Project),
            "spec" => Some(Level::Spec),
            "story" => Some(Level::Story),
            "task" => Some(Level::Task),
            _ => None,
        }
    }
}

/// O item que recebe o aval; a história e a tarefa só são únicas dentro da spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Project(String),
    Spec(String),
    Story { spec: String, story: String },
    Task { spec: String, task: String },
}

impl Target {
    pub fn level(&self) -> Level {
        match self {
            Target::Project(_) => Level::Project,
            Target::Spec(_) => Level::Spec,
            Target::Story { .. } => Level::Story,
            Target::Task { .. } => Level::Task,
        }
    }

    pub fn id(&self) -> String {
        match self {
            Target::Project(id) | Target::Spec(id) => id.clone(),
            Target::Story { spec, story } => task_ref::joined(spec, story, "/"),
            Target::Task { spec, task } => task_ref::joined(spec, task, "/"),
        }
    }
}

/// Aval de um item, com os mesmos campos nos quatro níveis; `extras` guarda as chaves que só um
/// nível usa (`correlation_hash` e `children_hash` do projeto), cruas e na ordem lida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub target: Target,
    pub desde: String,
    pub ate: String,
    pub pai: Option<String>,
    pub plano: String,
    pub regra: String,
    pub motivo: String,
    pub data: String,
    pub revogado: Option<String>,
    pub revogado_motivo: Option<String>,
    pub extras: Vec<(String, String)>,
}

impl Record {
    pub fn is_revoked(&self) -> bool {
        self.revogado.is_some()
    }

    pub fn revoke(&mut self, data: &str, motivo: &str) {
        self.revogado = Some(data.to_string());
        self.revogado_motivo = Some(motivo.to_string());
    }

    /// Desfaz o fim gravado: o aval volta a valer até o mesmo `ate`.
    pub fn reactivate(&mut self) {
        self.revogado = None;
        self.revogado_motivo = None;
    }

    pub fn extra(&self, key: &str) -> Option<&str> {
        self.extras
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// As palavras do usuário entre aspas. O arquivo da história também guarda as decisões, e uma quebra
    /// de linha no meio delas viraria outra chave.
    fn words(&self, text: &str) -> String {
        match self.target {
            Target::Story { .. } => quoted(&plain_words(text)),
            _ => quoted(text),
        }
    }

    /// Campos comuns, na ordem do bloco, já no formato do YAML.
    fn common_fields(&self) -> [(&'static str, String); 11] {
        [
            ("nivel", self.target.level().as_str().to_string()),
            ("id", self.target.id()),
            ("desde", self.desde.clone()),
            ("ate", self.ate.clone()),
            ("pai", or_null(self.pai.as_deref())),
            ("plano", or_null(Some(self.plano.as_str()))),
            ("regra", or_null(Some(self.regra.as_str()))),
            ("motivo", self.words(&self.motivo)),
            ("data", self.data.clone()),
            ("revogado", or_null(self.revogado.as_deref())),
            (
                "revogado_motivo",
                self.revogado_motivo
                    .as_deref()
                    .map_or(NULL.into(), |motivo| self.words(motivo)),
            ),
        ]
    }

    /// Linhas do bloco `autonomy`: os onze campos, os extras e, na spec com pai, o `projeto` que
    /// as versões publicadas leem.
    pub fn block_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("{BLOCK_KEY}:")];
        let common = self.common_fields();
        let extras = self.extras.iter().map(|(key, value)| (key.as_str(), value));
        for (key, value) in common
            .iter()
            .map(|(key, value)| (*key, value))
            .chain(extras)
        {
            lines.push(format!("  {key}: {value}"));
        }
        if let (Target::Spec(_), Some(pai)) = (&self.target, &self.pai) {
            lines.push(format!("  projeto: {pai}"));
        }
        lines
    }

    /// Item da lista `autonomy_history`, numa linha só.
    pub fn history_item(&self) -> String {
        let fields: Vec<String> = self
            .common_fields()
            .iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect();
        format!("  - {{{}}}", fields.join(", "))
    }
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", yaml_escape(value))
}

fn or_null(value: Option<&str>) -> String {
    value
        .filter(|value| !value.is_empty())
        .unwrap_or(NULL)
        .to_string()
}

/// Lê o bloco `autonomy` das linhas (front-matter ou `estado.yml`). Sem o bloco, ou com valor na
/// própria linha (`autonomy: null`), é `None`. O formato publicado, sem `nivel`, `id`, `pai` e
/// `plano`, é lido pelo alvo; bloco de outro item ou sem `desde`, `ate` ou `data` é erro.
pub fn parse_block(target: &Target, lines: &[&str]) -> Result<Option<Record>> {
    let header = format!("{BLOCK_KEY}:");
    let Some(start) = lines
        .iter()
        .position(|line| *line == header || line.starts_with(&format!("{header} ")))
    else {
        return Ok(None);
    };
    if lines[start].trim_end() != header {
        return Ok(None);
    }
    let fields = fields(&lines[start + 1..]);
    if fields.is_empty() {
        return Ok(None);
    }
    check_identity(target, &fields)?;
    for key in REQUIRED_KEYS {
        if value(&fields, key).is_none() {
            bail!("bloco autonomy sem o campo {key}; corrija o arquivo ou revogue o aval");
        }
    }
    let text = |key: &str| value(&fields, key).unwrap_or_default();
    Ok(Some(Record {
        target: target.clone(),
        desde: text("desde"),
        ate: text("ate"),
        pai: value(&fields, "pai").or_else(|| value(&fields, "projeto")),
        plano: text("plano"),
        regra: text("regra"),
        motivo: text("motivo"),
        data: text("data"),
        revogado: value(&fields, "revogado"),
        revogado_motivo: value(&fields, "revogado_motivo"),
        extras: fields
            .into_iter()
            .filter(|(key, _)| !KNOWN_KEYS.contains(&key.as_str()))
            .collect(),
    }))
}

/// Pares `chave: valor` das linhas recuadas logo abaixo da chave, crus; vale a primeira
/// ocorrência de cada chave.
fn fields(lines: &[&str]) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let indented = lines.iter().take_while(|line| line.starts_with(' '));
    for line in indented.filter(|line| !line.trim_start().starts_with('#')) {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        if pairs.iter().all(|(seen, _)| seen != key) {
            pairs.push((key.to_string(), value.trim().to_string()));
        }
    }
    pairs
}

/// Valor de um campo conhecido, sem aspas; vazio, `null` e `~` são ausentes.
fn value(fields: &[(String, String)], key: &str) -> Option<String> {
    let raw = fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())?;
    if matches!(raw, "" | NULL | "~") {
        return None;
    }
    let unquoted = raw
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map_or_else(|| raw.to_string(), yaml_unescape);
    Some(unquoted)
}

fn check_identity(target: &Target, fields: &[(String, String)]) -> Result<()> {
    let expected_level = target.level().as_str();
    if let Some(nivel) = value(fields, "nivel").filter(|nivel| nivel != expected_level) {
        bail!("bloco autonomy com nivel {nivel}, mas o item é de nivel {expected_level}");
    }
    let expected_id = target.id();
    if let Some(id) = value(fields, "id").filter(|id| *id != expected_id) {
        bail!("bloco autonomy com id {id}, mas o item é {expected_id}");
    }
    Ok(())
}
