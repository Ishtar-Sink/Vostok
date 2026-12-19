//! Leitura e validação da rodada de perguntas e a conversão de cada pergunta de e para o arquivo.

use anyhow::{anyhow, bail, Result};
use serde_json::{Map, Value};

use super::yaml;
use crate::commands::task::is_spec_id;

const MIN_OPTIONS: usize = 2;
const MAX_OPTIONS: usize = 5;
const OPTION_IDS: [&str; MAX_OPTIONS] = ["A", "B", "C", "D", "E"];

#[derive(Debug, Clone)]
pub struct Choice {
    pub id: String,
    pub rotulo: String,
    pub consequencia: String,
}

#[derive(Debug, Clone)]
pub struct Code {
    pub antes: String,
    pub depois: String,
    pub linguagem: String,
}

#[derive(Debug, Clone)]
pub struct Dependency {
    pub pergunta: String,
    pub opcao: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Draft {
    pub titulo: String,
    pub decide: String,
    pub hoje: String,
    pub spec_preve: String,
    pub opcoes: Vec<Choice>,
    pub recomendada: String,
    pub porque: String,
    pub sugerido_em: String,
    pub codigo: Option<Code>,
    pub exemplo: String,
    pub specs: Vec<String>,
    pub depende: Option<Dependency>,
}

pub struct Round {
    pub number: u32,
    pub drafts: Vec<Draft>,
}

/// Lê a rodada em YAML; a primeira falha cita a pergunta e o campo.
pub fn parse_round(text: &str, project_scope: bool) -> Result<Round> {
    let value = yaml::parse(text)?;
    let root = value
        .as_object()
        .ok_or_else(|| anyhow!("a rodada pede um mapa com rodada e perguntas"))?;
    let number = round_number(root)?;
    let items = root
        .get("perguntas")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| anyhow!("perguntas: a rodada pede ao menos uma pergunta"))?;
    let mut drafts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let draft = draft_from(item, project_scope).map_err(|error| {
            let title = item.get("titulo").and_then(Value::as_str).unwrap_or("");
            match title.is_empty() {
                true => anyhow!("pergunta {}: {error}", index + 1),
                false => anyhow!("pergunta {} (\"{title}\"): {error}", index + 1),
            }
        })?;
        drafts.push(draft);
    }
    Ok(Round { number, drafts })
}

fn round_number(root: &Map<String, Value>) -> Result<u32> {
    root.get("rodada")
        .and_then(Value::as_str)
        .and_then(|text| text.trim().parse::<u32>().ok())
        .filter(|number| *number > 0)
        .ok_or_else(|| anyhow!("rodada: o campo pede um inteiro maior que zero"))
}

fn draft_from(value: &Value, project_scope: bool) -> Result<Draft> {
    let map = value
        .as_object()
        .ok_or_else(|| anyhow!("a pergunta pede um mapa de campos"))?;
    let opcoes = choices(map)?;
    let recomendada = required(map, "recomendada")?;
    if !opcoes.iter().any(|choice| choice.id == recomendada) {
        let ids: Vec<&str> = opcoes.iter().map(|choice| choice.id.as_str()).collect();
        bail!(
            "recomendada: {recomendada} não está entre as opções ({})",
            ids.join(", ")
        );
    }
    Ok(Draft {
        titulo: required(map, "titulo")?,
        decide: required(map, "decide")?,
        hoje: optional(map, "hoje")?,
        spec_preve: optional(map, "spec_preve")?,
        opcoes,
        recomendada,
        porque: required(map, "porque")?,
        sugerido_em: optional(map, "sugerido_em")?,
        codigo: code(map)?,
        exemplo: optional(map, "exemplo")?,
        specs: specs(map, project_scope)?,
        depende: dependency(map)?,
    })
}

fn required(map: &Map<String, Value>, key: &str) -> Result<String> {
    let text = optional(map, key)?;
    if text.is_empty() {
        bail!("falta o campo {key}");
    }
    Ok(text)
}

fn optional(map: &Map<String, Value>, key: &str) -> Result<String> {
    match map.get(key) {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.trim().to_string()),
        Some(_) => bail!("{key}: o campo pede um texto"),
    }
}

fn choices(map: &Map<String, Value>) -> Result<Vec<Choice>> {
    let items = map
        .get("opcoes")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("falta o campo opcoes"))?;
    if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&items.len()) {
        bail!(
            "opcoes: use de {MIN_OPTIONS} a {MAX_OPTIONS} opções (veio {})",
            items.len()
        );
    }
    let mut choices: Vec<Choice> = Vec::new();
    for item in items {
        let fields = item
            .as_object()
            .ok_or_else(|| anyhow!("opcoes: cada opção pede id, rotulo e consequencia"))?;
        let choice = Choice {
            id: required(fields, "id").map_err(|e| anyhow!("opcoes: {e}"))?,
            rotulo: required(fields, "rotulo").map_err(|e| anyhow!("opcoes: {e}"))?,
            consequencia: required(fields, "consequencia").map_err(|e| {
                anyhow!(
                    "opcoes: {e} na opção {}",
                    fields.get("id").and_then(Value::as_str).unwrap_or("")
                )
            })?,
        };
        if !OPTION_IDS.contains(&choice.id.as_str()) {
            bail!("opcoes: o id {} fica fora de A a E", choice.id);
        }
        if choices.iter().any(|other| other.id == choice.id) {
            bail!("opcoes: o id {} aparece mais de uma vez", choice.id);
        }
        choices.push(choice);
    }
    Ok(choices)
}

fn code(map: &Map<String, Value>) -> Result<Option<Code>> {
    let Some(value) = map.get("codigo") else {
        return Ok(None);
    };
    let fields = value
        .as_object()
        .ok_or_else(|| anyhow!("codigo: o campo pede antes, depois e linguagem"))?;
    Ok(Some(Code {
        antes: optional(fields, "antes")?,
        depois: optional(fields, "depois")?,
        linguagem: optional(fields, "linguagem")?,
    }))
}

fn specs(map: &Map<String, Value>, project_scope: bool) -> Result<Vec<String>> {
    let Some(value) = map.get("specs") else {
        return Ok(Vec::new());
    };
    if !project_scope {
        bail!("specs: o campo só vale no escopo de projeto (PRJ-NNN)");
    }
    let items = value
        .as_array()
        .ok_or_else(|| anyhow!("specs: o campo pede uma lista de IDs de spec"))?;
    let mut ids = Vec::new();
    for item in items {
        let id = item.as_str().unwrap_or("").trim();
        if !is_spec_id(id) {
            bail!("specs: {id:?} não é um ID de spec (SPEC-NNN)");
        }
        ids.push(id.to_string());
    }
    Ok(ids)
}

fn dependency(map: &Map<String, Value>) -> Result<Option<Dependency>> {
    let Some(value) = map.get("depende") else {
        return Ok(None);
    };
    let fields = value
        .as_object()
        .ok_or_else(|| anyhow!("depende: o campo pede pergunta e, se quiser, opcao"))?;
    let pergunta = required(fields, "pergunta").map_err(|e| anyhow!("depende: {e}"))?;
    let digits = pergunta.strip_prefix("Q-").unwrap_or("");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        bail!("depende: a pergunta {pergunta} não está no formato Q-NN");
    }
    let opcao = optional(fields, "opcao")?;
    if !opcao.is_empty() && !OPTION_IDS.contains(&opcao.as_str()) {
        bail!("depende: a opcao {opcao} fica fora de A a E");
    }
    Ok(Some(Dependency {
        pergunta,
        opcao: (!opcao.is_empty()).then_some(opcao),
    }))
}

impl Draft {
    /// Os campos da pergunta com os nomes do contrato, sem os opcionais vazios.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "titulo", &self.titulo, true);
        put(&mut map, "decide", &self.decide, true);
        put(&mut map, "hoje", &self.hoje, false);
        put(&mut map, "spec_preve", &self.spec_preve, false);
        map.insert("opcoes".into(), self.choices_value());
        put(&mut map, "recomendada", &self.recomendada, true);
        put(&mut map, "porque", &self.porque, true);
        put(&mut map, "sugerido_em", &self.sugerido_em, false);
        if let Some(code) = &self.codigo {
            map.insert("codigo".into(), code.to_value());
        }
        put(&mut map, "exemplo", &self.exemplo, false);
        if !self.specs.is_empty() {
            map.insert("specs".into(), strings(&self.specs));
        }
        if let Some(dependency) = &self.depende {
            map.insert("depende".into(), dependency.to_value());
        }
        Value::Object(map)
    }

    fn choices_value(&self) -> Value {
        let items = self.opcoes.iter().map(|choice| {
            let mut map = Map::new();
            put(&mut map, "id", &choice.id, true);
            put(&mut map, "rotulo", &choice.rotulo, true);
            put(&mut map, "consequencia", &choice.consequencia, true);
            Value::Object(map)
        });
        Value::Array(items.collect())
    }

    /// Lê a pergunta do arquivo de perguntas, com as mesmas regras da gravação.
    pub fn from_value(value: &Value) -> Result<Draft> {
        draft_from(value, true)
    }
}

impl Code {
    fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "antes", &self.antes, true);
        put(&mut map, "depois", &self.depois, true);
        put(&mut map, "linguagem", &self.linguagem, true);
        Value::Object(map)
    }
}

impl Dependency {
    fn to_value(&self) -> Value {
        let mut map = Map::new();
        put(&mut map, "pergunta", &self.pergunta, true);
        if let Some(opcao) = &self.opcao {
            put(&mut map, "opcao", opcao, true);
        }
        Value::Object(map)
    }
}

fn put(map: &mut Map<String, Value>, key: &str, text: &str, always: bool) {
    if always || !text.is_empty() {
        map.insert(key.into(), Value::String(text.into()));
    }
}

fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}
