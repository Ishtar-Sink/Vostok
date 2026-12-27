//! Arquivo de perguntas por escopo (`work/perguntas/<escopo>.yml`), os IDs `Q-NN` e o histórico
//! das respostas.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{Map, Value};

use super::depend;
use super::format::{Draft, Round};
use super::yaml;
use crate::commands::project::is_project_id;
use crate::commands::spec;
use crate::commands::task::is_spec_id;
use crate::harness::Harness;
use crate::support::sha256_hex;

const ID_PREFIX: &str = "Q-";

#[derive(Debug, Clone)]
pub struct Reply {
    pub opcao: String,
    pub texto: String,
    pub comentario: String,
    pub origem: String,
    pub data: String,
    /// A marca da resposta de origem quando esta foi dada; vazia sem dependência.
    pub base: String,
}

#[derive(Debug, Clone)]
pub struct Question {
    pub id: String,
    pub round: u32,
    pub draft: Draft,
    /// A última resposta é a vigente.
    pub replies: Vec<Reply>,
}

#[derive(Debug)]
pub struct QuestionFile {
    pub scope: String,
    /// Hash do conteúdo lido; vazio quando o arquivo ainda não existe.
    pub sha256: String,
    pub questions: Vec<Question>,
}

pub fn question_id(number: u32) -> String {
    format!("{ID_PREFIX}{number:02}")
}

/// Se o texto está no formato `Q-NN`, com ao menos um dígito.
pub fn is_question_id(text: &str) -> bool {
    text.strip_prefix(ID_PREFIX)
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

const FOLDER: &str = "perguntas";

/// A pasta `work/perguntas`, ao lado da pasta das decisões.
pub fn folder(harness: &Harness) -> Result<PathBuf> {
    let decisions = spec::decisions_file(harness, "SPEC-000")?;
    let work = decisions
        .parent()
        .and_then(|folder| folder.parent())
        .ok_or_else(|| anyhow!("não foi possível achar a pasta work do harness"))?;
    Ok(work.join(FOLDER))
}

/// Caminho do arquivo de perguntas do escopo, ao lado da pasta das decisões.
pub fn file_path(harness: &Harness, scope: &str) -> Result<PathBuf> {
    spec::decisions_file(harness, scope)?;
    Ok(folder(harness)?.join(format!("{scope}.yml")))
}

/// Só o que está direto na pasta conta: as subpastas são do formato antigo.
pub fn has_question_files(folder: &Path) -> Result<bool> {
    let unreadable = || {
        format!(
            "não foi possível ler {}; confira as permissões e rode de novo",
            folder.display()
        )
    };
    for entry in fs::read_dir(folder).with_context(unreadable)? {
        let path = entry.with_context(unreadable)?.path();
        if path.is_file() && path.extension().is_some_and(|extension| extension == "yml") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Os escopos que têm arquivo de perguntas, em ordem.
pub fn scopes(harness: &Harness) -> Result<Vec<String>> {
    let folder = folder(harness)?;
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(&folder)
        .with_context(|| format!("não foi possível ler {}", folder.display()))?;
    let mut found: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != "yml" {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_string();
            (is_spec_id(&name) || is_project_id(&name)).then_some(name)
        })
        .collect();
    found.sort();
    Ok(found)
}

impl QuestionFile {
    /// O arquivo do escopo, vazio quando ainda não existe.
    pub fn load(harness: &Harness, scope: &str) -> Result<QuestionFile> {
        let path = file_path(harness, scope)?;
        let mut file = QuestionFile {
            scope: scope.to_string(),
            sha256: String::new(),
            questions: Vec::new(),
        };
        if !path.exists() {
            return Ok(file);
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("não foi possível ler {}", path.display()))?;
        file.sha256 = sha256_hex(text.as_bytes());
        let value = yaml::parse(&text).map_err(|error| anyhow!("{}: {error}", path.display()))?;
        let items = value
            .get("perguntas")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for item in &items {
            file.questions.push(Question::from_value(item)?);
        }
        Ok(file)
    }

    /// Acrescenta a rodada com os próximos IDs e devolve os IDs criados.
    pub fn append_round(&mut self, round: Round) -> Result<Vec<String>> {
        let last = self.questions.iter().map(|q| q.round).max().unwrap_or(0);
        if round.number <= last {
            bail!(
                "rodada {}: a última rodada gravada é {last}; use uma rodada maior",
                round.number
            );
        }
        let mut next = self.last_number();
        let mut ids = Vec::new();
        let mut added = Vec::new();
        for draft in round.drafts {
            next += 1;
            let id = question_id(next);
            ids.push(id.clone());
            added.push(Question {
                id,
                round: round.number,
                draft,
                replies: Vec::new(),
            });
        }
        depend::validate(&self.questions, &added)?;
        self.questions.extend(added);
        Ok(ids)
    }

    /// O maior número de `Q-NN` do arquivo; 0 sem perguntas.
    pub fn last_number(&self) -> u32 {
        self.questions
            .iter()
            .filter_map(|q| q.number())
            .max()
            .unwrap_or(0)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Question> {
        self.questions.iter_mut().find(|question| question.id == id)
    }

    /// Grava num arquivo temporário e renomeia, para nunca deixar o arquivo pela metade.
    pub fn save(&self, harness: &Harness) -> Result<()> {
        let path = file_path(harness, &self.scope)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .with_context(|| format!("não foi possível criar {}", folder.display()))?;
        }
        let temporary = path.with_extension("yml.tmp");
        fs::write(&temporary, yaml::emit(&self.to_value()))
            .with_context(|| format!("não foi possível gravar {}", temporary.display()))?;
        fs::rename(&temporary, &path)
            .with_context(|| format!("não foi possível gravar {}", path.display()))
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("escopo".into(), Value::String(self.scope.clone()));
        let items = self.questions.iter().map(Question::to_value).collect();
        map.insert("perguntas".into(), Value::Array(items));
        Value::Object(map)
    }
}

impl Question {
    fn number(&self) -> Option<u32> {
        self.id.strip_prefix(ID_PREFIX)?.parse().ok()
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), Value::String(self.id.clone()));
        map.insert("rodada".into(), Value::String(self.round.to_string()));
        if let Value::Object(fields) = self.draft.to_value() {
            map.extend(fields);
        }
        let replies = self.replies.iter().map(Reply::to_value).collect();
        map.insert("respostas".into(), Value::Array(replies));
        Value::Object(map)
    }

    fn from_value(value: &Value) -> Result<Question> {
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let round = text("rodada").parse().map_err(|_| {
            anyhow!("rodada: o arquivo de perguntas tem uma rodada que não é número")
        })?;
        let replies = value
            .get("respostas")
            .and_then(Value::as_array)
            .map(|items| items.iter().map(Reply::from_value).collect())
            .unwrap_or_default();
        Ok(Question {
            id: text("id"),
            round,
            draft: Draft::from_value(value)?,
            replies,
        })
    }
}

impl Reply {
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        for (key, text) in [
            ("opcao", &self.opcao),
            ("texto", &self.texto),
            ("comentario", &self.comentario),
            ("origem", &self.origem),
            ("data", &self.data),
            ("base", &self.base),
        ] {
            if key != "base" || !text.is_empty() {
                map.insert(key.into(), Value::String(text.clone()));
            }
        }
        Value::Object(map)
    }

    fn from_value(value: &Value) -> Reply {
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        Reply {
            opcao: text("opcao"),
            texto: text("texto"),
            comentario: text("comentario"),
            origem: text("origem"),
            data: text("data"),
            base: text("base"),
        }
    }
}
