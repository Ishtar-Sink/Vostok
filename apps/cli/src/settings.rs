//! Configurações liberadas no painel, grupo a grupo: lista fechada, leitura, validação e gravação (SPEC-052, SPEC-082, DEC-007).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Map, Value};

use crate::harness::Harness;
use crate::settings_catalog::{catalog, group_of, CatalogEntry, EntryKind, FILES, GROUPS};
use crate::support::{sha256_hex, yaml_escape, yaml_unescape};

const TASKS: &str = "tasks.yml";
const DOCUMENTS: &str = "documents.yml";
const AUTONOMY: &str = "autonomy.yml";
const REVIEWERS: [&str; 2] = ["usuario", "coordenador"];
const EFFECTS: [&str; 5] = ["push", "tag", "release", "issue_comment", "issue_close"];

/// Valor de uma configuração: número inteiro, texto ou lista de textos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Int(i64),
    Text(String),
    List(Vec<String>),
}

impl SettingValue {
    pub fn to_json(&self) -> Value {
        match self {
            SettingValue::Int(number) => json!(number),
            SettingValue::Text(text) => json!(text),
            SettingValue::List(items) => json!(items),
        }
    }

    /// Inteiro, texto ou lista só de textos; qualquer outro valor JSON é recusado.
    pub fn from_json(value: &Value) -> Option<SettingValue> {
        match value {
            Value::Number(number) => number.as_i64().map(SettingValue::Int),
            Value::String(text) => Some(SettingValue::Text(text.clone())),
            Value::Array(items) => items
                .iter()
                .map(|item| item.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .map(SettingValue::List),
            _ => None,
        }
    }
}

/// Valores das chaves da lista fechada e o sha256 de cada arquivo lido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSnapshot {
    pub files: BTreeMap<String, String>,
    pub values: BTreeMap<String, SettingValue>,
}

impl SettingsSnapshot {
    pub fn to_json(&self) -> Value {
        let values: Map<String, Value> = self
            .values
            .iter()
            .map(|(key, value)| (key.clone(), value.to_json()))
            .collect();
        json!({ "arquivos": self.files, "valores": values })
    }
}

/// Pedido de gravação: os valores novos e o sha256 lido de cada arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsRequest {
    pub values: BTreeMap<String, SettingValue>,
    pub files: BTreeMap<String, String>,
}

impl SettingsRequest {
    pub fn from_json(body: &Value) -> Result<SettingsRequest, SettingsError> {
        let mut errors = BTreeMap::new();
        let mut values = BTreeMap::new();
        match body.get("valores").and_then(Value::as_object) {
            Some(object) => {
                for (key, value) in object {
                    match SettingValue::from_json(value) {
                        Some(value) => {
                            values.insert(key.clone(), value);
                        }
                        None => {
                            errors.insert(key.clone(), "tipo de valor não aceito".to_string());
                        }
                    }
                }
            }
            None => {
                errors.insert(
                    "valores".to_string(),
                    "o corpo deve ter o objeto valores".to_string(),
                );
            }
        }
        let files = request_files(body, &mut errors);
        if errors.is_empty() {
            Ok(SettingsRequest { values, files })
        } else {
            Err(SettingsError::Invalid(errors))
        }
    }
}

/// O objeto `arquivos` do corpo: o sha256 lido de cada arquivo, com os erros por chave.
fn request_files(body: &Value, errors: &mut BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    match body.get("arquivos").and_then(Value::as_object) {
        Some(object) => {
            for (name, sha) in object {
                match sha.as_str() {
                    Some(sha) => {
                        files.insert(name.clone(), sha.to_string());
                    }
                    None => {
                        errors.insert(
                            format!("arquivos.{name}"),
                            "o sha256 deve ser um texto".to_string(),
                        );
                    }
                }
            }
        }
        None => {
            errors.insert(
                "arquivos".to_string(),
                "o corpo deve ter o objeto arquivos com o sha256 de cada arquivo lido".to_string(),
            );
        }
    }
    files
}

#[derive(Debug)]
pub enum SettingsError {
    /// Mensagem de erro por chave; nada foi gravado.
    Invalid(BTreeMap<String, String>),
    /// O arquivo mudou depois da leitura; nada foi gravado.
    Conflict {
        file: String,
    },
    Io(anyhow::Error),
}

impl From<anyhow::Error> for SettingsError {
    fn from(error: anyhow::Error) -> Self {
        SettingsError::Io(error)
    }
}

impl From<std::io::Error> for SettingsError {
    fn from(error: std::io::Error) -> Self {
        SettingsError::Io(error.into())
    }
}

// --- Lista fechada ---

enum Rule {
    Range(i64, i64),
    ReviewKinds,
    PersistDir,
    Readme,
    Snippets,
    Extensions,
    Choice(&'static [&'static str]),
    Effects,
}

#[derive(PartialEq)]
enum Kind {
    Int,
    Text,
    List,
}

impl Rule {
    fn kind(&self) -> Kind {
        match self {
            Rule::Range(..) => Kind::Int,
            Rule::PersistDir | Rule::Readme | Rule::Choice(_) => Kind::Text,
            Rule::ReviewKinds | Rule::Snippets | Rule::Extensions | Rule::Effects => Kind::List,
        }
    }
}

struct KeySpec {
    name: &'static str,
    file: &'static str,
    key: &'static str,
    rule: Rule,
}

const fn spec(name: &'static str, file: &'static str, key: &'static str, rule: Rule) -> KeySpec {
    KeySpec {
        name,
        file,
        key,
        rule,
    }
}

const KEYS: [KeySpec; 15] = [
    spec(
        "tasks.evidence_review_kinds",
        TASKS,
        "evidence_review_kinds",
        Rule::ReviewKinds,
    ),
    spec(
        "tasks.evidence_baseline_timeout",
        TASKS,
        "evidence_baseline_timeout",
        Rule::Range(0, 3600),
    ),
    spec(
        "tasks.evidence_title_max",
        TASKS,
        "evidence_title_max",
        Rule::Range(20, 200),
    ),
    spec("tasks.persist_dir", TASKS, "persist_dir", Rule::PersistDir),
    spec(
        "tasks.persist_max_mb",
        TASKS,
        "persist_max_mb",
        Rule::Range(0, 1024),
    ),
    spec(
        "tasks.persist_readme",
        TASKS,
        "persist_readme",
        Rule::Readme,
    ),
    spec(
        "tasks.regression_ignore",
        TASKS,
        "regression_ignore",
        Rule::Snippets,
    ),
    spec(
        "tasks.regression_alert",
        TASKS,
        "regression_alert",
        Rule::Snippets,
    ),
    spec(
        "documents.embed_max_mb",
        DOCUMENTS,
        "embed_max_mb",
        Rule::Range(0, 100),
    ),
    spec(
        "documents.text_extensions",
        DOCUMENTS,
        "text_extensions",
        Rule::Extensions,
    ),
    spec(
        "documents.image_extensions",
        DOCUMENTS,
        "image_extensions",
        Rule::Extensions,
    ),
    spec(
        "documents.video_extensions",
        DOCUMENTS,
        "video_extensions",
        Rule::Extensions,
    ),
    spec(
        "autonomy.evidence_review",
        AUTONOMY,
        "evidence_review",
        Rule::Choice(&REVIEWERS),
    ),
    spec(
        "autonomy.max_decisions",
        AUTONOMY,
        "max_decisions",
        Rule::Range(0, 1000),
    ),
    spec(
        "autonomy.external_effects",
        AUTONOMY,
        "external_effects",
        Rule::Effects,
    ),
];

fn key_spec(name: &str) -> Option<&'static KeySpec> {
    KEYS.iter().find(|spec| spec.name == name)
}

// --- Leitura do subconjunto de YAML ---

enum Style {
    Scalar { quoted: bool },
    Inline,
    Block { indent: usize },
}

/// Linhas `start..=end` de uma chave de primeiro nível, o valor lido e o comentário da linha.
struct Entry {
    start: usize,
    end: usize,
    style: Style,
    raw: String,
    items: Vec<String>,
    comment: String,
}

fn key_line(lines: &[&str], key: &str) -> Option<usize> {
    lines.iter().position(|line| {
        line.strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    })
}

/// Separa o valor do comentário (espaço seguido de `#`, fora de aspas duplas); o comentário
/// guarda os espaços que o antecedem.
fn split_comment(rest: &str) -> (&str, &str) {
    let bytes = rest.as_bytes();
    let mut quoted = false;
    for index in 0..bytes.len() {
        match bytes[index] {
            b'"' => quoted = !quoted,
            b'#' if !quoted && index > 0 && matches!(bytes[index - 1], b' ' | b'\t') => {
                let value = rest[..index].trim_end();
                let value_end = value.len();
                return (value.trim_start(), &rest[value_end..]);
            }
            _ => {}
        }
    }
    (rest.trim(), "")
}

/// Texto sem as aspas; `true` quando estava entre aspas duplas.
fn unquote(value: &str) -> (String, bool) {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return (yaml_unescape(&value[1..value.len() - 1]), true);
    }
    if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
        return (value[1..value.len() - 1].to_string(), false);
    }
    (value.to_string(), false)
}

/// Itens de uma lista na linha (`[a, "b, c", d]`), separados por vírgula fora de aspas duplas.
fn inline_items(value: &str) -> Vec<String> {
    let inner = value
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or("");
    let mut items = Vec::new();
    let mut item = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for character in inner.chars() {
        if escaped {
            escaped = false;
        } else if quoted && character == '\\' {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character == ',' && !quoted {
            items.push(std::mem::take(&mut item));
            continue;
        }
        item.push(character);
    }
    items.push(item);
    items
        .iter()
        .map(|item| unquote(item).0)
        .filter(|item| !item.is_empty())
        .collect()
}

fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.is_empty() || trimmed.starts_with('#')
}

fn block_item(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("-\t"))
}

fn parse_entry(lines: &[&str], index: usize) -> Entry {
    let line = lines[index];
    let rest = line.split_once(':').map_or("", |(_, rest)| rest);
    let (value, comment) = split_comment(rest);
    let mut entry = Entry {
        start: index,
        end: index,
        style: Style::Inline,
        raw: String::new(),
        items: Vec::new(),
        comment: comment.to_string(),
    };
    if value.starts_with('[') {
        entry.items = inline_items(value);
    } else if value.is_empty() {
        let mut indent = None;
        for (offset, next) in lines.iter().enumerate().skip(index + 1) {
            if is_blank_or_comment(next) {
                continue;
            }
            let Some(item) = block_item(next) else {
                break;
            };
            indent.get_or_insert(next.len() - next.trim_start().len());
            entry.end = offset;
            entry.items.push(unquote(split_comment(item).0).0);
        }
        entry.style = Style::Block {
            indent: indent.unwrap_or(2),
        };
    } else {
        let (raw, quoted) = unquote(value);
        entry.raw = raw;
        entry.style = Style::Scalar { quoted };
    }
    entry
}

fn find_entry(content: &str, key: &str) -> Option<Entry> {
    let lines: Vec<&str> = content.lines().collect();
    key_line(&lines, key).map(|index| parse_entry(&lines, index))
}

/// Conteúdo do arquivo de `config/` embutido no binário: os valores padrão.
fn defaults(file: &str) -> Result<String> {
    let bytes = crate::embedded::file(&format!("config/{file}"))
        .ok_or_else(|| anyhow!("config/{file} não está embutido no binário"))?;
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

fn entry_value(spec: &KeySpec, entry: &Entry) -> Option<SettingValue> {
    match (spec.rule.kind(), &entry.style) {
        (Kind::Int, Style::Scalar { .. }) => entry.raw.parse().ok().map(SettingValue::Int),
        (Kind::Text, Style::Scalar { .. }) => Some(SettingValue::Text(entry.raw.clone())),
        (Kind::Text, Style::Block { .. }) if entry.items.is_empty() => {
            Some(SettingValue::Text(String::new()))
        }
        (Kind::List, Style::Inline | Style::Block { .. }) => {
            Some(SettingValue::List(entry.items.clone()))
        }
        _ => None,
    }
}

fn empty_value(spec: &KeySpec) -> SettingValue {
    match spec.rule.kind() {
        Kind::Int => SettingValue::Int(0),
        Kind::Text => SettingValue::Text(String::new()),
        Kind::List => SettingValue::List(Vec::new()),
    }
}

/// Linhas de um bloco `external_effects:`: a da chave, a última do bloco e cada efeito (índice, nome, ligado).
type EffectsBlock = (usize, usize, Vec<(usize, String, bool)>);

/// Bloco `external_effects:`: índice da linha da chave, índice da última linha do bloco e, para cada
/// linha recuada `nome: valor`, o índice, o nome e se o valor é `true`.
fn effects_block(lines: &[&str]) -> Option<EffectsBlock> {
    let start = key_line(lines, "external_effects")?;
    let mut end = start;
    let mut items = Vec::new();
    for (offset, line) in lines.iter().enumerate().skip(start + 1) {
        let indented = line.starts_with([' ', '\t']);
        if !(indented || is_blank_or_comment(line)) {
            break;
        }
        end = offset;
        if line.trim_start().starts_with('#') || !indented {
            continue;
        }
        if let Some((name, rest)) = line.trim_start().split_once(':') {
            items.push((
                offset,
                name.trim().to_string(),
                split_comment(rest).0 == "true",
            ));
        }
    }
    while end > start && is_blank_or_comment(lines[end]) && !lines[end].starts_with([' ', '\t']) {
        end -= 1;
    }
    Some((start, end, items))
}

fn enabled_effects(content: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = content.lines().collect();
    let (_, _, items) = effects_block(&lines)?;
    Some(
        EFFECTS
            .iter()
            .filter(|name| items.iter().any(|(_, item, on)| item == *name && *on))
            .map(|name| name.to_string())
            .collect(),
    )
}

/// Valor do projeto; sem a chave, ou com valor que não se lê, o do arquivo embutido.
fn value_of(spec: &KeySpec, project_content: &str, default_content: &str) -> SettingValue {
    if matches!(spec.rule, Rule::Effects) {
        return [project_content, default_content]
            .iter()
            .find_map(|content| enabled_effects(content))
            .map(SettingValue::List)
            .unwrap_or_else(|| empty_value(spec));
    }
    [project_content, default_content]
        .iter()
        .find_map(|content| {
            find_entry(content, spec.key).and_then(|entry| entry_value(spec, &entry))
        })
        .unwrap_or_else(|| empty_value(spec))
}

/// Os cinco tipos de evidência que podem pedir aval, lidos do `tasks.yml` do projeto.
fn review_kind_options(tasks_content: &str) -> Vec<String> {
    [
        ("evidence_automatic", "automática"),
        ("evidence_from_verify", "automática, da verificação"),
        ("evidence_diff", "diff"),
        ("evidence_manual", "manual"),
        ("evidence_print", "print"),
    ]
    .iter()
    .map(|(key, default)| {
        find_entry(tasks_content, key)
            .filter(|entry| matches!(entry.style, Style::Scalar { .. }))
            .map(|entry| entry.raw)
            .filter(|raw| !raw.is_empty())
            .unwrap_or_else(|| default.to_string())
    })
    .collect()
}

/// Conteúdo e sha256 de um arquivo de `config/`.
struct ConfigFile {
    path: PathBuf,
    content: String,
    sha: String,
}

fn read_config(harness: &Harness, name: &str) -> Result<ConfigFile> {
    let path = harness.config_file(name);
    let bytes =
        fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))?;
    let content = String::from_utf8(bytes.clone())
        .with_context(|| format!("{} não está em UTF-8", path.display()))?;
    Ok(ConfigFile {
        path,
        sha: sha256_hex(&bytes),
        content,
    })
}

/// Como `read_config`, mas o arquivo ausente vale o padrão: conteúdo e sha256 vazios.
fn read_config_or_default(harness: &Harness, name: &str) -> Result<ConfigFile> {
    let path = harness.config_file(name);
    if path.exists() {
        return read_config(harness, name);
    }
    Ok(ConfigFile {
        path,
        content: String::new(),
        sha: String::new(),
    })
}

struct Current {
    files: BTreeMap<&'static str, ConfigFile>,
    values: BTreeMap<String, SettingValue>,
}

fn read_current(harness: &Harness) -> Result<Current> {
    let mut files = BTreeMap::new();
    let mut defaults_by_file = BTreeMap::new();
    for name in [TASKS, DOCUMENTS, AUTONOMY] {
        let file = if name == AUTONOMY {
            read_config_or_default(harness, name)?
        } else {
            read_config(harness, name)?
        };
        files.insert(name, file);
        defaults_by_file.insert(name, defaults(name)?);
    }
    let values = KEYS
        .iter()
        .map(|spec| {
            let value = value_of(
                spec,
                &files[spec.file].content,
                &defaults_by_file[spec.file],
            );
            (spec.name.to_string(), value)
        })
        .collect();
    Ok(Current { files, values })
}

/// Valores das 15 chaves da lista fechada e o sha256 dos três arquivos; o da autonomia vem vazio
/// quando o arquivo não existe.
pub fn read_evidence_settings(harness: &Harness) -> Result<SettingsSnapshot> {
    let current = read_current(harness)?;
    Ok(SettingsSnapshot {
        files: current
            .files
            .iter()
            .map(|(name, file)| (name.to_string(), file.sha.clone()))
            .collect(),
        values: current.values,
    })
}

// --- Leitura geral (SPEC-092) ---

/// Valor de uma chave no subconjunto de YAML lido pelo vostok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeValue {
    Scalar { text: String, quoted: bool },
    Inline(Vec<String>),
    Items(Vec<String>),
    Literal(String),
    Map,
    Empty,
}

/// Uma chave do arquivo: o caminho `pai.filho`, o recuo, a linha da chave e a última linha do valor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyNode {
    pub path: String,
    pub indent: usize,
    pub start: usize,
    pub end: usize,
    pub value: NodeValue,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Próxima linha com conteúdo (nem vazia nem comentário) a partir de `from`.
fn next_content(lines: &[&str], from: usize) -> Option<usize> {
    (from..lines.len()).find(|&index| !is_blank_or_comment(lines[index]))
}

/// Chaves de `lines` a partir de `index` com recuo maior que `parent` (todas, sem `parent`),
/// gravadas em `out` com o prefixo `prefix`. Devolve o índice da primeira linha fora do nível e a
/// última linha usada.
fn parse_level(
    lines: &[&str],
    mut index: usize,
    parent: Option<usize>,
    prefix: &str,
    out: &mut Vec<KeyNode>,
) -> (usize, Option<usize>) {
    let mut last = None;
    while let Some(current) = next_content(lines, index) {
        let line = lines[current];
        let indent = indent_of(line);
        if parent.is_some_and(|parent| indent <= parent) {
            break;
        }
        index = current + 1;
        let Some((name, rest)) = line.trim_start().split_once(':') else {
            last = Some(current);
            continue;
        };
        if block_item(line).is_some() || line.trim_start() == "-" {
            last = Some(current);
            continue;
        }
        let path = if prefix.is_empty() {
            name.trim().to_string()
        } else {
            format!("{prefix}.{}", name.trim())
        };
        let (value, _) = split_comment(rest);
        let mut node = KeyNode {
            path,
            indent,
            start: current,
            end: current,
            value: NodeValue::Empty,
        };
        if value.starts_with('|') {
            let mut body = Vec::new();
            let mut cursor = current + 1;
            while cursor < lines.len()
                && (lines[cursor].trim().is_empty() || indent_of(lines[cursor]) > indent)
            {
                body.push(cursor);
                cursor += 1;
            }
            while body.last().is_some_and(|&row| lines[row].trim().is_empty()) {
                body.pop();
            }
            if let Some(&row) = body.last() {
                node.end = row;
            }
            index = node.end + 1;
            node.value = NodeValue::Literal(strip_indent(lines, current + 1, node.end));
            last = Some(node.end);
            out.push(node);
            continue;
        }
        if value.starts_with('[') {
            node.value = NodeValue::Inline(inline_items(value));
        } else if !value.is_empty() {
            let (text, quoted) = unquote(value);
            node.value = NodeValue::Scalar { text, quoted };
        } else if let Some(next) = next_content(lines, current + 1) {
            let next_indent = indent_of(lines[next]);
            if block_item(lines[next]).is_some() && next_indent >= indent {
                let mut items = Vec::new();
                let mut cursor = next;
                while let Some(row) = next_content(lines, cursor) {
                    let row_indent = indent_of(lines[row]);
                    match block_item(lines[row]) {
                        Some(item) if row_indent == next_indent => {
                            items.push(unquote(split_comment(item).0).0)
                        }
                        _ if row_indent > next_indent => {}
                        _ => break,
                    }
                    node.end = row;
                    cursor = row + 1;
                }
                index = node.end + 1;
                node.value = NodeValue::Items(items);
            } else if next_indent > indent {
                node.value = NodeValue::Map;
                let position = out.len();
                let path = node.path.clone();
                out.push(node);
                let (next_index, child_last) =
                    parse_level(lines, current + 1, Some(indent), &path, out);
                index = next_index;
                if let Some(child_last) = child_last {
                    out[position].end = child_last;
                }
                last = Some(out[position].end);
                continue;
            }
        }
        last = Some(node.end);
        out.push(node);
    }
    (index, last)
}

/// Linhas `from..=to` sem o recuo da primeira linha não vazia, unidas por `\n`.
fn strip_indent(lines: &[&str], from: usize, to: usize) -> String {
    if from > to {
        return String::new();
    }
    let rows = &lines[from..=to];
    let base = rows
        .iter()
        .find(|line| !line.trim().is_empty())
        .map_or(0, |line| indent_of(line));
    rows.iter()
        .map(|line| {
            if indent_of(line) >= base {
                &line[base..]
            } else {
                line.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Todas as chaves do arquivo, na ordem; os filhos de um mapa vêm depois do pai.
pub fn key_nodes(content: &str) -> Vec<KeyNode> {
    let lines: Vec<&str> = content.lines().collect();
    let mut out = Vec::new();
    parse_level(&lines, 0, None, "", &mut out);
    out
}

/// Valor cru de um nó, como texto YAML: num escalar ou numa lista na linha, o texto depois de
/// `chave:` sem o comentário; nos demais, as linhas do valor sem o recuo da primeira.
fn yaml_text(lines: &[&str], node: &KeyNode) -> String {
    match node.value {
        NodeValue::Scalar { .. } | NodeValue::Inline(_) => {
            let rest = lines[node.start]
                .split_once(':')
                .map_or("", |(_, rest)| rest);
            split_comment(rest).0.to_string()
        }
        _ => strip_indent(lines, node.start + 1, node.end),
    }
}

fn stem_of(file: &str) -> &str {
    file.strip_suffix(".yml").unwrap_or(file)
}

/// Nós do arquivo fora do catálogo, com a chave completa: um nó é coberto quando ele ou um ancestral
/// está no catálogo; um ancestral de alguma entrada é aberto; os demais ficam fora, sem os filhos.
fn unknown_nodes<'a>(file: &str, nodes: &'a [KeyNode]) -> Vec<(String, &'a KeyNode)> {
    let stem = stem_of(file);
    let entries: Vec<&str> = catalog()
        .iter()
        .filter(|entry| entry.file == file)
        .map(|entry| entry.key)
        .collect();
    let mut closed: Vec<String> = Vec::new();
    let mut unknown = Vec::new();
    for node in nodes {
        let key = format!("{stem}.{}", node.path);
        if closed
            .iter()
            .any(|prefix| key.starts_with(&format!("{prefix}.")))
        {
            continue;
        }
        if entries.contains(&key.as_str()) {
            closed.push(key);
            continue;
        }
        let opened = format!("{key}.");
        if entries.iter().any(|entry| entry.starts_with(&opened)) {
            continue;
        }
        closed.push(key.clone());
        unknown.push((key, node));
    }
    unknown
}

/// Chaves (`<arquivo>.<caminho>`) que a leitura geral mostra como fora do catálogo.
pub fn unknown_keys(file: &str, content: &str) -> Vec<String> {
    let nodes = key_nodes(content);
    unknown_nodes(file, &nodes)
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

/// Uma chave lida: a entrada do catálogo (sem ela, fora do catálogo), o tipo e o valor.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyReading {
    pub key: String,
    pub file: String,
    pub kind: EntryKind,
    pub entry: Option<&'static CatalogEntry>,
    pub value: Value,
}

/// Leitura de todas as chaves: o sha256 de cada arquivo (vazio quando ausente) e as chaves.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogReading {
    pub files: BTreeMap<String, String>,
    pub keys: Vec<KeyReading>,
}

fn catalog_value(entry: &CatalogEntry, lines: &[&str], node: &KeyNode) -> Option<Value> {
    match (entry.kind, &node.value) {
        (EntryKind::Number, NodeValue::Scalar { text, .. }) => {
            text.parse::<i64>().ok().map(Value::from)
        }
        (
            EntryKind::Text | EntryKind::Options | EntryKind::Path | EntryKind::Color,
            NodeValue::Scalar { text, .. },
        ) => Some(json!(text)),
        (
            EntryKind::Text | EntryKind::Options | EntryKind::Path | EntryKind::Color,
            NodeValue::Empty,
        ) => Some(json!("")),
        (EntryKind::Bool, NodeValue::Scalar { text, .. }) => match text.as_str() {
            "true" => Some(json!(true)),
            "false" => Some(json!(false)),
            _ => None,
        },
        (EntryKind::List, NodeValue::Inline(items) | NodeValue::Items(items)) => Some(json!(items)),
        (EntryKind::List, NodeValue::Empty) => Some(json!([])),
        (EntryKind::Block, NodeValue::Literal(text)) => Some(json!(text)),
        (EntryKind::Yaml, _) => Some(json!(yaml_text(lines, node))),
        _ => None,
    }
}

/// Todas as chaves dos 12 arquivos de `config/`: o valor do projeto ou, sem a chave, o do arquivo
/// embutido; as chaves fora do catálogo vêm como texto YAML, na ordem do arquivo do projeto.
pub fn read_all_settings(harness: &Harness) -> Result<CatalogReading> {
    let mut files = BTreeMap::new();
    let mut keys = Vec::new();
    for (file, _) in FILES {
        let project = read_config_or_default(harness, file)?;
        let default = defaults(file)?;
        let project_lines: Vec<&str> = project.content.lines().collect();
        let default_lines: Vec<&str> = default.lines().collect();
        let project_nodes = key_nodes(&project.content);
        let default_nodes = key_nodes(&default);
        for entry in catalog().iter().filter(|entry| entry.file == file) {
            let (_, path) = entry.key.split_once('.').unwrap_or((entry.key, ""));
            let found = project_nodes
                .iter()
                .find(|node| node.path == path)
                .map(|node| (project_lines.as_slice(), node))
                .or_else(|| {
                    default_nodes
                        .iter()
                        .find(|node| node.path == path)
                        .map(|node| (default_lines.as_slice(), node))
                });
            let Some((lines, node)) = found else {
                continue;
            };
            let (kind, value) = match catalog_value(entry, lines, node) {
                Some(value) => (entry.kind, value),
                None => (EntryKind::Yaml, json!(yaml_text(lines, node))),
            };
            keys.push(KeyReading {
                key: entry.key.to_string(),
                file: file.to_string(),
                kind,
                entry: Some(entry),
                value,
            });
        }
        for (key, node) in unknown_nodes(file, &project_nodes) {
            keys.push(KeyReading {
                key,
                file: file.to_string(),
                kind: EntryKind::Yaml,
                entry: None,
                value: json!(yaml_text(&project_lines, node)),
            });
        }
        files.insert(file.to_string(), project.sha);
    }
    Ok(CatalogReading { files, keys })
}

impl CatalogReading {
    /// `{"arquivos": {...}, "chaves": [...]}` do `GET /api/configuracoes`.
    pub fn to_json(&self) -> Value {
        let keys: Vec<Value> = self
            .keys
            .iter()
            .map(|reading| {
                let mut object = Map::new();
                object.insert("chave".into(), json!(reading.key));
                object.insert("arquivo".into(), json!(reading.file));
                object.insert("tipo".into(), json!(reading.kind.tipo()));
                match reading.entry {
                    Some(entry) => {
                        object.insert("rotulo".into(), json!(entry.label));
                        object.insert("ajuda".into(), json!(entry.help));
                        object.insert("grupo".into(), json!(entry.group));
                        object.insert("estrutural".into(), json!(entry.structural));
                        if let Some(warning) = entry.warning {
                            object.insert("aviso".into(), json!(warning));
                        }
                        if let Some(skill) = entry.skill {
                            object.insert(
                                "skill".into(),
                                json!({"nome": skill.name, "pedido": skill.request}),
                            );
                        }
                        if reading.kind == EntryKind::Options {
                            object.insert("opcoes".into(), json!(entry.options));
                        }
                        if let (EntryKind::Path, Some(spec)) = (reading.kind, entry.path) {
                            object.insert(
                                "caminho".into(),
                                json!({"base": spec.base.nome(), "alvo": spec.target.nome()}),
                            );
                        }
                    }
                    None => {
                        let label = reading
                            .key
                            .split_once('.')
                            .map_or(reading.key.as_str(), |(_, path)| path);
                        object.insert("rotulo".into(), json!(label));
                        object.insert(
                            "ajuda".into(),
                            json!("Chave fora do catálogo do harness: edite o texto YAML."),
                        );
                        object.insert(
                            "grupo".into(),
                            json!(group_of(&reading.file).unwrap_or_default()),
                        );
                        object.insert("estrutural".into(), json!(false));
                        object.insert("catalogo".into(), json!(false));
                    }
                }
                object.insert("valor".into(), reading.value.clone());
                Value::Object(object)
            })
            .collect();
        let groups: Vec<Value> = GROUPS
            .iter()
            .map(|(name, anchor)| json!({"nome": name, "ancora": anchor}))
            .collect();
        json!({"grupos": groups, "arquivos": self.files, "chaves": keys})
    }
}

// --- Validação ---

fn type_error(kind: Kind) -> String {
    match kind {
        Kind::Int => "o valor deve ser um número inteiro",
        Kind::Text => "o valor deve ser um texto",
        Kind::List => "o valor deve ser uma lista de textos",
    }
    .to_string()
}

fn first_repeated(items: &[String]) -> Option<&String> {
    let mut seen = BTreeSet::new();
    items.iter().find(|item| !seen.insert(item.as_str()))
}

fn check_review_kinds(items: &[String], options: &[String]) -> Result<Vec<String>, String> {
    if let Some(unknown) = items.iter().find(|item| !options.contains(item)) {
        return Err(format!("tipo de evidência desconhecido: {unknown}"));
    }
    if let Some(repeated) = first_repeated(items) {
        return Err(format!("tipo repetido: {repeated}"));
    }
    Ok(items.to_vec())
}

fn check_persist_dir(dir: &str) -> Result<String, String> {
    if dir.is_empty() {
        return Ok(String::new());
    }
    let mut chars = dir.chars();
    let drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
    if dir.starts_with(['/', '\\']) || drive {
        return Err("o caminho deve ser relativo à raiz do projeto".to_string());
    }
    if dir.split(['/', '\\']).any(|segment| segment == "..") {
        return Err("o caminho não pode ter ..".to_string());
    }
    if !dir.contains("<SPEC>") {
        return Err("o caminho deve ter <SPEC>".to_string());
    }
    Ok(dir.to_string())
}

fn check_readme(name: &str) -> Result<String, String> {
    let valid = name.len() > ".md".len() && name.ends_with(".md") && !name.contains(['/', '\\']);
    if valid {
        Ok(name.to_string())
    } else {
        Err("o nome deve ser um arquivo .md, sem barra".to_string())
    }
}

fn check_snippets(items: &[String]) -> Result<Vec<String>, String> {
    let items: Vec<String> = items.iter().map(|item| item.trim().to_string()).collect();
    if items.iter().any(String::is_empty) {
        return Err("os trechos não podem ser vazios".to_string());
    }
    if items
        .iter()
        .any(|item| item.contains('"') || item.contains(" #"))
    {
        return Err("o trecho não pode ter aspas duplas nem espaço seguido de #".to_string());
    }
    if let Some(repeated) = first_repeated(&items) {
        return Err(format!("trecho repetido: {repeated}"));
    }
    Ok(items)
}

fn check_extensions(items: &[String]) -> Result<Vec<String>, String> {
    let mut normalized = Vec::new();
    for item in items {
        let trimmed = item.trim();
        let extension = trimmed.strip_prefix('.').unwrap_or(trimmed).to_lowercase();
        let valid = !extension.is_empty()
            && extension
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if !valid {
            return Err(format!(
                "extensão inválida: {trimmed}; use só letras minúsculas e números"
            ));
        }
        normalized.push(extension);
    }
    if let Some(repeated) = first_repeated(&normalized) {
        return Err(format!("extensão repetida: {repeated}"));
    }
    Ok(normalized)
}

fn check(spec: &KeySpec, value: &SettingValue, options: &[String]) -> Result<SettingValue, String> {
    match (&spec.rule, value) {
        (Rule::Range(min, max), SettingValue::Int(number)) => {
            if (*min..=*max).contains(number) {
                Ok(value.clone())
            } else {
                Err(format!("o valor deve estar entre {min} e {max}"))
            }
        }
        (Rule::Choice(options), SettingValue::Text(choice)) => {
            if options.contains(&choice.as_str()) {
                Ok(value.clone())
            } else {
                Err(format!("o valor deve ser {}", options.join(" ou ")))
            }
        }
        (Rule::Effects, SettingValue::List(items)) => {
            if let Some(unknown) = items.iter().find(|item| !EFFECTS.contains(&item.as_str())) {
                return Err(format!("efeito externo desconhecido: {unknown}"));
            }
            if let Some(repeated) = first_repeated(items) {
                return Err(format!("efeito repetido: {repeated}"));
            }
            Ok(SettingValue::List(
                EFFECTS
                    .iter()
                    .filter(|name| items.iter().any(|item| item == *name))
                    .map(|name| name.to_string())
                    .collect(),
            ))
        }
        (Rule::PersistDir, SettingValue::Text(dir)) => {
            check_persist_dir(dir).map(SettingValue::Text)
        }
        (Rule::Readme, SettingValue::Text(name)) => check_readme(name).map(SettingValue::Text),
        (Rule::ReviewKinds, SettingValue::List(items)) => {
            check_review_kinds(items, options).map(SettingValue::List)
        }
        (Rule::Snippets, SettingValue::List(items)) => {
            check_snippets(items).map(SettingValue::List)
        }
        (Rule::Extensions, SettingValue::List(items)) => {
            check_extensions(items).map(SettingValue::List)
        }
        _ => Err(type_error(spec.rule.kind())),
    }
}

/// Recusa a extensão que já está em outra das três listas, com as listas do pedido sobre as atuais.
fn check_cross_extensions(
    normalized: &BTreeMap<String, SettingValue>,
    current: &BTreeMap<String, SettingValue>,
    errors: &mut BTreeMap<String, String>,
) {
    let extension_keys: Vec<&str> = KEYS
        .iter()
        .filter(|spec| matches!(spec.rule, Rule::Extensions))
        .map(|spec| spec.name)
        .collect();
    let effective = |key: &str| match normalized.get(key).or_else(|| current.get(key)) {
        Some(SettingValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    for key in &extension_keys {
        let Some(SettingValue::List(items)) = normalized.get(*key) else {
            continue;
        };
        let clash = items.iter().find_map(|item| {
            extension_keys
                .iter()
                .filter(|other| *other != key)
                .find(|other| effective(other).contains(item))
                .map(|other| format!("extensão repetida: {item}, já está em {other}"))
        });
        if let Some(message) = clash {
            errors.insert(key.to_string(), message);
        }
    }
}

/// Confere todas as chaves do pedido e devolve os valores normalizados que diferem dos atuais.
fn validate(
    request: &SettingsRequest,
    current: &BTreeMap<String, SettingValue>,
    tasks_content: &str,
) -> Result<BTreeMap<String, SettingValue>, BTreeMap<String, String>> {
    let options = review_kind_options(tasks_content);
    let mut errors = BTreeMap::new();
    let mut normalized = BTreeMap::new();
    for (name, value) in &request.values {
        let Some(spec) = key_spec(name) else {
            errors.insert(
                name.clone(),
                "chave fora da lista de configurações liberadas".to_string(),
            );
            continue;
        };
        match check(spec, value, &options) {
            Ok(value) => {
                normalized.insert(name.clone(), value);
            }
            Err(message) => {
                errors.insert(name.clone(), message);
            }
        }
    }
    check_cross_extensions(&normalized, current, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(normalized
        .into_iter()
        .filter(|(name, value)| current.get(name) != Some(value))
        .collect())
}

// --- Gravação ---

/// Texto entre aspas quando o YAML lido pelo vostok o confundiria com outra coisa.
fn needs_quotes(item: &str) -> bool {
    item.is_empty()
        || item.starts_with([' ', '-', '?'])
        || item.ends_with(' ')
        || item.contains([
            ':', '#', ',', '[', ']', '{', '}', '"', '\'', '&', '*', '!', '|', '>', '%', '@', '`',
        ])
}

fn quoted(item: &str) -> String {
    format!("\"{}\"", yaml_escape(item))
}

fn list_item(item: &str) -> String {
    if needs_quotes(item) {
        quoted(item)
    } else {
        item.to_string()
    }
}

fn scalar_text(value: &SettingValue, keep_quotes: bool) -> String {
    match value {
        SettingValue::Int(number) => number.to_string(),
        SettingValue::Text(text) if keep_quotes || needs_quotes(text) => quoted(text),
        SettingValue::Text(text) => text.clone(),
        SettingValue::List(items) => format!(
            "[{}]",
            items
                .iter()
                .map(|item| list_item(item))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn block_lines(key: &str, indent: usize, comments: Vec<String>, items: &[String]) -> Vec<String> {
    let pad = " ".repeat(indent);
    std::iter::once(format!("{key}:"))
        .chain(comments)
        .chain(
            items
                .iter()
                .map(|item| format!("{pad}- {}", list_item(item))),
        )
        .collect()
}

fn entry_lines(spec: &KeySpec, entry: &Entry, lines: &[&str], value: &SettingValue) -> Vec<String> {
    let key = spec.key;
    match (&entry.style, value) {
        (Style::Block { indent }, SettingValue::List(items)) => {
            let comments = lines[entry.start + 1..=entry.end]
                .iter()
                .filter(|line| line.trim_start().starts_with('#'))
                .map(|line| line.to_string())
                .collect();
            block_lines(key, *indent, comments, items)
        }
        (Style::Scalar { quoted }, _) => {
            vec![format!(
                "{key}: {}{}",
                scalar_text(value, *quoted),
                entry.comment
            )]
        }
        _ => vec![format!(
            "{key}: {}{}",
            scalar_text(value, false),
            entry.comment
        )],
    }
}

fn appended_lines(spec: &KeySpec, value: &SettingValue) -> Vec<String> {
    match value {
        SettingValue::List(items) => block_lines(spec.key, 2, Vec::new(), items),
        _ => vec![format!("{}: {}", spec.key, scalar_text(value, false))],
    }
}

/// Troca só as linhas da chave, mantendo o fim de linha e a quebra final; a chave ausente vai
/// para o fim do arquivo.
fn render(content: &str, spec: &KeySpec, value: &SettingValue) -> String {
    if let (Rule::Effects, SettingValue::List(enabled)) = (&spec.rule, value) {
        return render_effects(content, enabled);
    }
    let eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut trailing = content.ends_with('\n');
    let mut out: Vec<String>;
    match key_line(&lines, spec.key) {
        Some(index) => {
            let entry = parse_entry(&lines, index);
            out = lines[..entry.start].iter().map(|l| l.to_string()).collect();
            out.extend(entry_lines(spec, &entry, &lines, value));
            out.extend(lines[entry.end + 1..].iter().map(|l| l.to_string()));
        }
        None => {
            out = lines.iter().map(|l| l.to_string()).collect();
            if out.last().is_some_and(|line| !line.trim().is_empty()) {
                out.push(String::new());
            }
            out.extend(appended_lines(spec, value));
            trailing = true;
        }
    }
    let mut rendered = out.join(eol);
    if trailing {
        rendered.push_str(eol);
    }
    rendered
}

/// Liga ou desliga cada efeito do bloco `external_effects:`, mantendo o recuo e o comentário da
/// linha; o efeito sem linha entra no fim do bloco, e sem o bloco ele é acrescentado ao arquivo.
fn render_effects(content: &str, enabled: &[String]) -> String {
    let eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut trailing = content.ends_with('\n');
    let on = |name: &str| enabled.iter().any(|item| item == name);
    let mut out: Vec<String>;
    match effects_block(&lines) {
        Some((_, end, items)) => {
            out = lines.iter().map(|l| l.to_string()).collect();
            for (index, name, _) in &items {
                let line = lines[*index];
                let indent = &line[..line.len() - line.trim_start().len()];
                let rest = line.trim_start().split_once(':').map_or("", |(_, r)| r);
                let comment = split_comment(rest).1;
                out[*index] = format!("{indent}{name}: {}{comment}", on(name));
            }
            let missing: Vec<String> = EFFECTS
                .iter()
                .filter(|name| !items.iter().any(|(_, item, _)| item == *name))
                .map(|name| format!("  {name}: {}", on(name)))
                .collect();
            for (offset, line) in missing.into_iter().enumerate() {
                out.insert(end + 1 + offset, line);
            }
        }
        None => {
            out = lines.iter().map(|l| l.to_string()).collect();
            if out.last().is_some_and(|line| !line.trim().is_empty()) {
                out.push(String::new());
            }
            out.push("external_effects:".to_string());
            out.extend(EFFECTS.iter().map(|name| format!("  {name}: {}", on(name))));
            trailing = true;
        }
    }
    let mut rendered = out.join(eol);
    if trailing {
        rendered.push_str(eol);
    }
    rendered
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Grava cada arquivo num `.tmp` e só depois renomeia; numa falha, restaura os já renomeados.
fn commit_files(writes: &[(&ConfigFile, String)]) -> Result<(), SettingsError> {
    for (file, content) in writes {
        if let Err(error) = fs::write(tmp_path(&file.path), content) {
            for (file, _) in writes {
                let _ = fs::remove_file(tmp_path(&file.path));
            }
            return Err(error.into());
        }
    }
    for (index, (file, _)) in writes.iter().enumerate() {
        if let Err(error) = fs::rename(tmp_path(&file.path), &file.path) {
            for (renamed, _) in &writes[..index] {
                let _ = fs::write(&renamed.path, &renamed.content);
            }
            for (pending, _) in &writes[index..] {
                let _ = fs::remove_file(tmp_path(&pending.path));
            }
            return Err(error.into());
        }
    }
    Ok(())
}

/// Grava as chaves do pedido, tudo ou nada, só sobre o conteúdo lido (sha256 do pedido).
pub fn write_evidence_settings(
    harness: &Harness,
    request: &SettingsRequest,
) -> Result<SettingsSnapshot, SettingsError> {
    let current = read_current(harness)?;
    let changes = validate(request, &current.values, &current.files[TASKS].content)
        .map_err(SettingsError::Invalid)?;
    let changed_files: BTreeSet<&'static str> = changes
        .keys()
        .filter_map(|name| key_spec(name))
        .map(|spec| spec.file)
        .collect();
    let missing: BTreeMap<String, String> = changed_files
        .iter()
        .filter(|file| !request.files.contains_key(**file))
        .map(|file| {
            (
                format!("arquivos.{file}"),
                "falta o sha256 lido do arquivo".to_string(),
            )
        })
        .collect();
    if !missing.is_empty() {
        return Err(SettingsError::Invalid(missing));
    }
    if changes.is_empty() {
        return Ok(read_evidence_settings(harness)?);
    }
    if let Some(file) = changed_files
        .iter()
        .find(|file| request.files[**file] != current.files[**file].sha)
    {
        return Err(SettingsError::Conflict {
            file: file.to_string(),
        });
    }
    let writes: Vec<(&ConfigFile, String)> = changed_files
        .iter()
        .map(|name| {
            let file = &current.files[name];
            let start = if file.content.is_empty() && *name == AUTONOMY {
                defaults(AUTONOMY).unwrap_or_default()
            } else {
                file.content.clone()
            };
            let content = changes
                .iter()
                .filter_map(|(key, value)| key_spec(key).map(|spec| (spec, value)))
                .filter(|(spec, _)| spec.file == *name)
                .fold(start, |content, (spec, value)| {
                    render(&content, spec, value)
                });
            (file, content)
        })
        .collect();
    commit_files(&writes)?;
    Ok(read_evidence_settings(harness)?)
}

// --- Gravação geral (SPEC-092) ---

const MAIN: &str = "main.yml";
const SPECS: &str = "specs.yml";
const MEMORY: &str = "memory.yml";
const NUMBER_ERROR: &str = "o valor deve ser um número inteiro maior ou igual a 0";
/// Menor valor aceito por chave numérica, além do 0 geral.
const MIN_NUMBERS: [(&str, i64); 1] = [("loops.brake_multiplier", 2)];
const COLOR_ERROR: &str = "a cor deve estar no formato #rrggbb";
const COLOR_QUOTE_ERROR: &str = "a cor deve ficar entre aspas, como \"#rrggbb\"";
const THEME_MAPS: [&str; 2] = ["documents.light", "documents.dark"];
const READ_BACK_ERROR: &str = "YAML inválido na linha 1: o texto não se lê de volta igual";

/// Pedido de gravação geral: o valor JSON de cada chave e o sha256 lido de cada arquivo.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneralRequest {
    pub values: BTreeMap<String, Value>,
    pub files: BTreeMap<String, String>,
}

impl GeneralRequest {
    pub fn from_json(body: &Value) -> Result<GeneralRequest, SettingsError> {
        let mut errors = BTreeMap::new();
        let values = match body.get("valores").and_then(Value::as_object) {
            Some(object) => object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            None => {
                errors.insert(
                    "valores".to_string(),
                    "o corpo deve ter o objeto valores".to_string(),
                );
                BTreeMap::new()
            }
        };
        let files = request_files(body, &mut errors);
        if errors.is_empty() {
            Ok(GeneralRequest { values, files })
        } else {
            Err(SettingsError::Invalid(errors))
        }
    }
}

/// O que a validação de uma chave precisa além do valor: os tipos de evidência aceitos e o maior
/// ID existente de cada contador do pedido.
struct CheckContext {
    review_options: Vec<String>,
    greatest_ids: BTreeMap<String, (String, u64)>,
}

/// Chave da lista fechada validada pelas regras de `check`; `autonomy.external_effects` não é
/// chave da leitura geral, que traz cada efeito como booleano.
fn closed_spec(key: &str) -> Option<&'static KeySpec> {
    key_spec(key).filter(|spec| !matches!(spec.rule, Rule::Effects))
}

fn check_general(
    reading: &KeyReading,
    value: &Value,
    context: &CheckContext,
) -> Result<Value, String> {
    if let Some(spec) = closed_spec(&reading.key) {
        let setting = SettingValue::from_json(value).ok_or_else(|| type_error(spec.rule.kind()))?;
        return check(spec, &setting, &context.review_options).map(|value| value.to_json());
    }
    match reading.kind {
        EntryKind::Number => check_number(&reading.key, value, context),
        EntryKind::Text | EntryKind::Path => value
            .as_str()
            .filter(|text| !text.contains(['\n', '\r']))
            .map(|text| json!(text))
            .ok_or_else(|| "o valor deve ser um texto de uma linha".to_string()),
        EntryKind::Color => check_color(value),
        EntryKind::Options => {
            let options = reading.entry.map_or(&[][..], |entry| entry.options);
            value
                .as_str()
                .filter(|choice| options.contains(choice))
                .map(|choice| json!(choice))
                .ok_or_else(|| format!("o valor deve ser uma das opções: {}", options.join(", ")))
        }
        EntryKind::Bool => value
            .as_bool()
            .map(Value::Bool)
            .ok_or_else(|| "o valor deve ser verdadeiro ou falso".to_string()),
        EntryKind::List => check_list(value)
            .and_then(|items| crate::settings_catalog_detail::check_profiles(&reading.key, items)),
        EntryKind::Block => value
            .as_str()
            .map(|text| json!(text))
            .ok_or_else(|| "o valor deve ser um texto".to_string()),
        EntryKind::Yaml => {
            let text = value
                .as_str()
                .ok_or_else(|| "o valor deve ser um texto".to_string())?;
            if !is_scalar_line(text) {
                check_yaml(text)?;
            }
            if THEME_MAPS.contains(&reading.key.as_str()) {
                check_theme_colors(text)?;
            }
            crate::settings_max_turns::check(&reading.key, text)?;
            Ok(json!(text))
        }
    }
}

/// `#` seguido de seis dígitos hexadecimais.
fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text[1..].chars().all(|digit| digit.is_ascii_hexdigit())
}

/// Cor vazia (usa a do harness) ou no formato `#rrggbb`.
fn check_color(value: &Value) -> Result<Value, String> {
    value
        .as_str()
        .filter(|text| text.is_empty() || is_hex_color(text))
        .map(|text| json!(text))
        .ok_or_else(|| COLOR_ERROR.to_string())
}

/// Confere os valores que começam por `#` num mapa de tokens de cor: entre aspas e no formato `#rrggbb`.
fn check_theme_colors(text: &str) -> Result<(), String> {
    for line in text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let Some((_, rest)) = line.split_once(':') else {
            continue;
        };
        let rest = rest.trim();
        if rest.starts_with('#') {
            return Err(COLOR_QUOTE_ERROR.to_string());
        }
        let value = unquote(split_comment(rest).0).0;
        if value.starts_with('#') && !is_hex_color(&value) {
            return Err(COLOR_ERROR.to_string());
        }
    }
    Ok(())
}

/// Inteiro maior ou igual a 0 (ou ao mínimo da chave, em `MIN_NUMBERS`); num contador de `sequences`, acima do maior ID existente (RF-08).
fn check_number(key: &str, value: &Value, context: &CheckContext) -> Result<Value, String> {
    let number = value
        .as_i64()
        .filter(|number| *number >= 0)
        .ok_or_else(|| NUMBER_ERROR.to_string())?;
    if let Some((_, min)) = MIN_NUMBERS.iter().find(|(name, _)| *name == key) {
        if number < *min {
            return Err(format!(
                "o valor deve ser um número inteiro maior ou igual a {min}"
            ));
        }
    }
    let greatest = key
        .strip_prefix("sequences.")
        .and_then(|counter| context.greatest_ids.get(counter));
    if let Some((id, greatest)) = greatest {
        if number as u64 <= *greatest {
            return Err(format!(
                "o menor valor aceito é {}: {id} já existe",
                greatest + 1
            ));
        }
    }
    Ok(json!(number))
}

/// Lista de textos sem itens vazios nem repetidos, com os espaços das pontas retirados.
fn check_list(value: &Value) -> Result<Vec<String>, String> {
    let items: Vec<String> = value
        .as_array()
        .ok_or_else(|| type_error(Kind::List))?
        .iter()
        .map(|item| item.as_str().map(|text| text.trim().to_string()))
        .collect::<Option<_>>()
        .ok_or_else(|| type_error(Kind::List))?;
    if items.iter().any(String::is_empty) {
        return Err("item vazio".to_string());
    }
    if let Some(repeated) = first_repeated(&items) {
        return Err(format!("item repetido: {repeated}"));
    }
    Ok(items)
}

/// Linha de YAML no formato `- item`, `chave: valor` ou `chave:`, sem o comentário.
fn is_yaml_line(content: &str) -> bool {
    let body = split_comment(content).0;
    if body.starts_with("- ") {
        return true;
    }
    let key = match body.strip_suffix(':') {
        Some(key) => key,
        None => match body.split_once(": ") {
            Some((key, _)) => key,
            None => return false,
        },
    };
    !key.trim().is_empty() && !key.starts_with(['[', '{', ' '])
}

/// Texto de uma linha que não é chave nem item: um valor escalar, gravado como `chave: valor`.
fn is_scalar_line(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains('\n') && !is_yaml_line(text.trim())
}

/// Confere o recuo e o formato de cada linha do subconjunto de YAML lido pelo vostok.
fn check_yaml(text: &str) -> Result<(), String> {
    let mut previous: Option<(usize, bool)> = None;
    for (index, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if is_blank_or_comment(line) {
            continue;
        }
        let invalid = |reason: &str| Err(format!("YAML inválido na linha {}: {reason}", index + 1));
        let leading = &line[..line.len() - line.trim_start().len()];
        if leading.chars().any(|character| character != ' ') {
            return invalid("use espaços no recuo");
        }
        let indent = leading.len();
        let expected = match previous {
            None => indent == 0,
            Some((last, opens)) => {
                indent % 2 == 0 && (indent <= last || (opens && indent == last + 2))
            }
        };
        if !expected {
            return invalid("recuo inesperado");
        }
        let content = line.trim();
        if !is_yaml_line(content) {
            return invalid("esperava chave: valor ou - item");
        }
        let item_map = content
            .strip_prefix("- ")
            .filter(|rest| is_yaml_line(rest) && !rest.starts_with(['-', '[']));
        previous = Some(match item_map {
            Some(rest) => (indent + 2, split_comment(rest).0.ends_with(':')),
            None => (indent, split_comment(content).0.ends_with(':')),
        });
    }
    Ok(())
}

/// Valor escalar de uma chave do arquivo do projeto ou, sem ela, do arquivo embutido.
fn config_scalar(harness: &Harness, file: &str, path: &str) -> Result<String> {
    let project = read_config_or_default(harness, file)?.content;
    let default = defaults(file)?;
    [project, default]
        .iter()
        .find_map(|content| {
            key_nodes(content)
                .into_iter()
                .find(|node| node.path == path)
                .and_then(|node| match node.value {
                    NodeValue::Scalar { text, .. } => Some(text),
                    _ => None,
                })
        })
        .ok_or_else(|| anyhow!("Configuração '{path}' não encontrada em {file}"))
}

/// Número de `<prefixo>-<dígitos>` no começo de `name`, com os dígitos por extenso, quando o
/// que vem depois passa em `follows`.
fn id_number<'a>(
    name: &'a str,
    prefix: &str,
    follows: impl Fn(&str) -> bool,
) -> Option<(&'a str, u64)> {
    let rest = name.strip_prefix(prefix)?.strip_prefix('-')?;
    let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, after) = rest.split_at(digits_len);
    if digits.is_empty() || !follows(after) {
        return None;
    }
    let id_len = prefix.len() + 1 + digits_len;
    digits.parse().ok().map(|number| (&name[..id_len], number))
}

fn keep_greatest(found: &mut Option<(String, u64)>, id: &str, number: u64) {
    if found
        .as_ref()
        .is_none_or(|(_, greatest)| number > *greatest)
    {
        *found = Some((id.to_string(), number));
    }
}

/// IDs nos nomes dos arquivos e pastas de `dir` (e das subpastas, com `recursive`).
fn collect_ids(dir: &Path, prefix: &str, recursive: bool, found: &mut Option<(String, u64)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let follows = |after: &str| after.is_empty() || after.starts_with(['-', '.']);
        if let Some((id, number)) = id_number(&name, prefix, follows) {
            keep_greatest(found, id, number);
        }
        if recursive && entry.path().is_dir() {
            collect_ids(&entry.path(), prefix, recursive, found);
        }
    }
}

/// Maior ID já criado para o contador de `sequences.yml`: as specs pelas pastas do trabalho e
/// do arquivo; as entradas da memória pelas linhas `## <ID>: ` do arquivo do tipo.
fn greatest_id(harness: &Harness, counter: &str) -> Result<Option<(String, u64)>> {
    let path_of = |key: &str| -> Result<PathBuf> {
        Ok(harness.resolve(&config_scalar(harness, MAIN, &format!("paths.{key}"))?))
    };
    let mut found = None;
    if counter == "specs" {
        let prefix = config_scalar(harness, SPECS, "id.prefix")?;
        for (key, recursive) in [
            ("specs", true),
            ("archive", false),
            ("tasks", false),
            ("plans", false),
        ] {
            collect_ids(&path_of(key)?, &prefix, recursive, &mut found);
        }
        return Ok(found);
    }
    let memory = read_config_or_default(harness, MEMORY)?.content;
    let memory = if memory.is_empty() {
        defaults(MEMORY)?
    } else {
        memory
    };
    let memory_type = key_nodes(&memory).into_iter().find_map(|node| {
        let kind = node.path.strip_suffix(".sequence")?;
        match &node.value {
            NodeValue::Scalar { text, .. } if text == counter => Some(kind.to_string()),
            _ => None,
        }
    });
    let Some(memory_type) = memory_type else {
        return Ok(None);
    };
    let prefix = config_scalar(harness, MEMORY, &format!("{memory_type}.prefix"))?;
    let file = config_scalar(harness, MEMORY, &format!("{memory_type}.file"))?;
    let content = fs::read_to_string(path_of("agent_memory")?.join(file)).unwrap_or_default();
    for line in content.lines() {
        let Some(heading) = line.strip_prefix("## ") else {
            continue;
        };
        if let Some((id, number)) = id_number(heading, &prefix, |after| after.starts_with(':')) {
            keep_greatest(&mut found, id, number);
        }
    }
    Ok(found)
}

fn check_context(harness: &Harness, request: &GeneralRequest) -> Result<CheckContext> {
    let tasks = read_config_or_default(harness, TASKS)?.content;
    let mut greatest_ids = BTreeMap::new();
    for counter in request
        .values
        .keys()
        .filter_map(|key| key.strip_prefix("sequences."))
    {
        if let Some(found) = greatest_id(harness, counter)? {
            greatest_ids.insert(counter.to_string(), found);
        }
    }
    Ok(CheckContext {
        review_options: review_kind_options(&tasks),
        greatest_ids,
    })
}

/// Como a chave está escrita no arquivo: recuo, nome, comentário da linha, aspas e, numa lista
/// em bloco, o recuo dos itens e os comentários entre eles.
struct KeyLayout {
    indent: String,
    name: String,
    comment: String,
    quoted: bool,
    block_items: Option<(usize, Vec<String>)>,
}

impl KeyLayout {
    fn of(lines: &[&str], node: &KeyNode) -> KeyLayout {
        let line = lines[node.start];
        let (name, rest) = line[node.indent..].split_once(':').unwrap_or((line, ""));
        let block_items = match node.value {
            NodeValue::Items(_) => {
                let body = &lines[node.start + 1..=node.end];
                let item_indent = body
                    .iter()
                    .find(|row| block_item(row).is_some())
                    .map_or(node.indent + 2, |row| indent_of(row));
                let comments = body
                    .iter()
                    .filter(|row| row.trim_start().starts_with('#'))
                    .map(|row| row.to_string())
                    .collect();
                Some((item_indent, comments))
            }
            _ => None,
        };
        KeyLayout {
            indent: line[..node.indent].to_string(),
            name: name.trim_end().to_string(),
            comment: split_comment(rest).1.to_string(),
            quoted: matches!(node.value, NodeValue::Scalar { quoted: true, .. }),
            block_items,
        }
    }

    fn fresh(indent: usize, name: &str) -> KeyLayout {
        KeyLayout {
            indent: " ".repeat(indent),
            name: name.to_string(),
            comment: String::new(),
            quoted: false,
            block_items: None,
        }
    }

    fn lines(&self, kind: EntryKind, value: &Value) -> Vec<String> {
        let Self {
            indent,
            name,
            comment,
            ..
        } = self;
        let nested = |text: &str| -> Vec<String> {
            let pad = format!("{indent}  ");
            text.split('\n')
                .map(|row| row.strip_suffix('\r').unwrap_or(row))
                .map(|row| {
                    if row.trim().is_empty() {
                        String::new()
                    } else {
                        format!("{pad}{row}")
                    }
                })
                .collect()
        };
        let text = value.as_str().unwrap_or_default();
        match kind {
            EntryKind::Number
            | EntryKind::Text
            | EntryKind::Options
            | EntryKind::Bool
            | EntryKind::Path
            | EntryKind::Color => {
                let scalar = match value {
                    Value::String(text) if self.quoted || needs_quotes(text) => quoted(text),
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                vec![format!("{indent}{name}: {scalar}{comment}")]
            }
            EntryKind::List => {
                let items: Vec<String> = value
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(list_item)
                            .collect()
                    })
                    .unwrap_or_default();
                match &self.block_items {
                    Some((item_indent, comments)) if !items.is_empty() => {
                        let pad = " ".repeat(*item_indent);
                        std::iter::once(format!("{indent}{name}:{comment}"))
                            .chain(comments.iter().cloned())
                            .chain(items.iter().map(|item| format!("{pad}- {item}")))
                            .collect()
                    }
                    _ => vec![format!("{indent}{name}: [{}]{comment}", items.join(", "))],
                }
            }
            EntryKind::Block => std::iter::once(format!("{indent}{name}: |{comment}"))
                .chain(if text.is_empty() {
                    Vec::new()
                } else {
                    nested(text)
                })
                .collect(),
            EntryKind::Yaml if is_scalar_line(text) => {
                vec![format!("{indent}{name}: {}{comment}", text.trim())]
            }
            EntryKind::Yaml => std::iter::once(format!("{indent}{name}:{comment}"))
                .chain(if text.trim().is_empty() {
                    Vec::new()
                } else {
                    nested(text)
                })
                .collect(),
        }
    }
}

/// Troca só as linhas da chave `path`, mantendo o fim de linha e a quebra final; a chave ausente
/// entra depois do pai, ou no fim do arquivo com os pais que faltam.
fn render_key(content: &str, path: &str, kind: EntryKind, value: &Value) -> String {
    let eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = content.lines().collect();
    let nodes = key_nodes(content);
    let mut out: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    let mut trailing = content.ends_with('\n');
    if let Some(node) = nodes.iter().find(|node| node.path == path) {
        let new_lines = KeyLayout::of(&lines, node).lines(kind, value);
        out.splice(node.start..=node.end, new_lines);
    } else {
        let segments: Vec<&str> = path.split('.').collect();
        let parent = (1..segments.len()).rev().find_map(|depth| {
            let ancestor = segments[..depth].join(".");
            nodes
                .iter()
                .find(|node| node.path == ancestor)
                .map(|node| (depth, node))
        });
        let (depth, base, at) = match parent {
            Some((depth, node)) => (depth, node.indent + 2, Some(node.end + 1)),
            None => (0, 0, None),
        };
        let mut added: Vec<String> = Vec::new();
        for (offset, segment) in segments[depth..segments.len() - 1].iter().enumerate() {
            added.push(format!("{}{segment}:", " ".repeat(base + 2 * offset)));
        }
        let indent = base + 2 * (segments.len() - 1 - depth);
        added.extend(KeyLayout::fresh(indent, segments[segments.len() - 1]).lines(kind, value));
        match at {
            Some(at) => {
                out.splice(at..at, added);
            }
            None => {
                if out.last().is_some_and(|line| !line.trim().is_empty()) {
                    out.push(String::new());
                }
                out.extend(added);
                trailing = true;
            }
        }
    }
    let mut rendered = out.join(eol);
    if trailing {
        rendered.push_str(eol);
    }
    rendered
}

/// Valor de um bloco ou de um texto YAML lido de volta do conteúdo gravado.
fn read_back(content: &str, path: &str, kind: EntryKind) -> Option<String> {
    let lines: Vec<&str> = content.lines().collect();
    let node = key_nodes(content)
        .into_iter()
        .find(|node| node.path == path)?;
    match (kind, &node.value) {
        (EntryKind::Block, NodeValue::Literal(text)) => Some(text.clone()),
        (EntryKind::Block, _) => None,
        _ => Some(yaml_text(&lines, &node)),
    }
}

/// Tipo com que a chave é gravada: o do catálogo nas chaves da lista fechada, validadas pelas
/// regras de `check`; nas demais, o da leitura.
fn write_kind(reading: &KeyReading) -> EntryKind {
    match (closed_spec(&reading.key), reading.entry) {
        (Some(_), Some(entry)) => entry.kind,
        _ => reading.kind,
    }
}

/// Grava as chaves do pedido em qualquer dos 12 arquivos, tudo ou nada, só sobre o conteúdo
/// lido (sha256 do pedido), trocando só as linhas de cada chave (RF-06, RF-08, RNF-02).
pub fn write_all_settings(
    harness: &Harness,
    request: &GeneralRequest,
) -> Result<CatalogReading, SettingsError> {
    let reading = read_all_settings(harness)?;
    let context = check_context(harness, request)?;
    let mut errors = BTreeMap::new();
    let mut accepted: Vec<(&KeyReading, Value)> = Vec::new();
    for (key, value) in &request.values {
        let Some(current) = reading.keys.iter().find(|item| &item.key == key) else {
            errors.insert(
                key.clone(),
                "chave inexistente nas configurações".to_string(),
            );
            continue;
        };
        match check_general(current, value, &context) {
            Ok(value) => accepted.push((current, value)),
            Err(message) => {
                errors.insert(key.clone(), message);
            }
        }
    }
    let closed_values = |pairs: &mut dyn Iterator<Item = (&KeyReading, &Value)>| {
        pairs
            .filter(|(reading, _)| closed_spec(&reading.key).is_some())
            .filter_map(|(reading, value)| {
                SettingValue::from_json(value).map(|value| (reading.key.clone(), value))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let normalized = closed_values(&mut accepted.iter().map(|(reading, value)| (*reading, value)));
    let current = closed_values(&mut reading.keys.iter().map(|item| (item, &item.value)));
    check_cross_extensions(&normalized, &current, &mut errors);
    if !errors.is_empty() {
        return Err(SettingsError::Invalid(errors));
    }
    let changes: Vec<(&KeyReading, Value)> = accepted
        .into_iter()
        .filter(|(reading, value)| reading.value != *value)
        .collect();
    let changed_files: BTreeSet<&str> = changes
        .iter()
        .map(|(reading, _)| reading.file.as_str())
        .collect();
    let missing: BTreeMap<String, String> = changed_files
        .iter()
        .filter(|file| !request.files.contains_key(**file))
        .map(|file| {
            (
                format!("arquivos.{file}"),
                "falta o sha256 lido do arquivo".to_string(),
            )
        })
        .collect();
    if !missing.is_empty() {
        return Err(SettingsError::Invalid(missing));
    }
    if changes.is_empty() {
        return Ok(reading);
    }
    let mut files = Vec::new();
    for name in &changed_files {
        let file = read_config_or_default(harness, name)?;
        if request.files[*name] != file.sha {
            return Err(SettingsError::Conflict {
                file: name.to_string(),
            });
        }
        files.push((*name, file));
    }
    let mut writes: Vec<(&ConfigFile, String)> = Vec::new();
    for (name, file) in &files {
        let start = if file.sha.is_empty() {
            defaults(name)?
        } else {
            file.content.clone()
        };
        let in_file: Vec<(&str, EntryKind, &Value)> = changes
            .iter()
            .filter(|(reading, _)| reading.file == *name)
            .map(|(reading, value)| {
                let (_, path) = reading.key.split_once('.').unwrap_or(("", &reading.key));
                (path, write_kind(reading), value)
            })
            .collect();
        let content = in_file.iter().fold(start, |content, (path, kind, value)| {
            render_key(&content, path, *kind, value)
        });
        for (path, kind, value) in &in_file {
            let literal = matches!(kind, EntryKind::Block | EntryKind::Yaml);
            if literal && read_back(&content, path, *kind).as_deref() != value.as_str() {
                errors.insert(format!("{}.{path}", stem_of(name)), READ_BACK_ERROR.into());
            }
        }
        writes.push((file, content));
    }
    if !errors.is_empty() {
        return Err(SettingsError::Invalid(errors));
    }
    commit_files(&writes)?;
    Ok(read_all_settings(harness)?)
}
