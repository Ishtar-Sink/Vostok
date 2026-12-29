//! Andamento de um caso manual: a pasta dele, as marcas e as notas salvas antes da decisão e os anexos
//! de antes e de depois (SPEC-135, RF-08, RF-10).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{Map, Value};

use super::evidence_marks::{MarkItem, MarkList, Marks};
use super::manual_case;
use super::metrics::cursors::Lock;
use super::question::yaml;
use crate::safe_write;
use crate::support::sha256_hex;

/// Pasta dos casos, dentro da pasta das evidências.
pub const FOLDER: &str = "manual";
pub const FILE: &str = "andamento.yml";
pub const DISCARDED: &str =
    "o roteiro mudou: as marcas e as notas salvas foram descartadas; os anexos ficaram";
const LOCK_BUSY: &str =
    "outra gravação deste caso está em andamento; tente de novo; nada foi gravado";
const LOCK_NAME_LENGTH: usize = 16;

/// O que foi feito no caso até agora, sem decisão registrada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub script_hash: String,
    pub before: Before,
    pub marks: Marks,
    /// Nota de cada item, pela chave dele (`1`, `A1`, `B1`).
    pub notes: BTreeMap<String, String>,
    pub attachments: Vec<Attachment>,
    pub retest_reason: String,
}

/// Resultado do teste antes da mudança, ou por que ele não existe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Before {
    pub marks: Marks,
    pub missing_reason: String,
}

impl Before {
    /// Falta o resultado de algum dos `items` do `Antes:`, sem motivo para ele não existir.
    pub(crate) fn is_pending(&self, items: usize) -> bool {
        let unmarked = |number| {
            let item = MarkItem {
                list: MarkList::Before,
                number,
            };
            self.marks.mark_of(item).is_none()
        };
        self.missing_reason.is_empty() && (1..=items).any(unmarked)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub stage: Stage,
    pub file: String,
    pub origin: Origin,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Before,
    After,
}

impl Stage {
    const ALL: [Self; 2] = [Self::Before, Self::After];

    /// Forma do `andamento.yml` e do comando.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Self::Before => "antes",
            Self::After => "depois",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stage| stage.as_str() == text)
    }
}

/// Quem pôs o anexo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    Agent,
}

impl Origin {
    const ALL: [Self; 2] = [Self::User, Self::Agent];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "usuario",
            Self::Agent => "agente",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|origin| origin.as_str() == text)
    }
}

/// Andamento lido e o aviso do que o roteiro novo descartou.
#[derive(Debug)]
pub struct Loaded {
    pub progress: Progress,
    pub discarded: Option<&'static str>,
}

/// Anexo com o caminho no disco; `legacy` é o arquivo do caminho antigo da evidência.
#[derive(Debug)]
pub struct Listed {
    pub attachment: Attachment,
    pub path: PathBuf,
    pub legacy: bool,
}

/// Caso manual de uma evidência, com o roteiro que está na tarefa agora.
#[derive(Debug, Clone)]
pub struct Case {
    evidence_dir: PathBuf,
    name: String,
    script_hash: String,
    has_script: bool,
    locks: PathBuf,
}

impl Case {
    pub fn new(evidence_dir: &Path, name: &str, lines: &[&str], locks: &Path) -> Case {
        Case {
            evidence_dir: evidence_dir.to_path_buf(),
            name: name.to_string(),
            script_hash: manual_case::script_hash(lines),
            has_script: manual_case::has_script(lines),
            locks: locks.to_path_buf(),
        }
    }

    pub fn folder(&self) -> PathBuf {
        self.evidence_dir.join(FOLDER).join(&self.name)
    }

    pub fn stage_folder(&self, stage: Stage) -> PathBuf {
        self.folder().join(stage.folder())
    }

    pub(crate) fn has_script(&self) -> bool {
        self.has_script
    }

    pub(crate) fn script_hash(&self) -> &str {
        &self.script_hash
    }

    /// Arquivo da evidência manual como ela era antes de ter anexos.
    pub(crate) fn legacy_path(&self) -> PathBuf {
        self.evidence_dir.join(&self.name)
    }

    fn file(&self) -> PathBuf {
        self.folder().join(FILE)
    }

    /// Diz se o resultado se liga ao texto e aos anexos; senão, segue ligado ao arquivo, como antes.
    pub(crate) fn uses_case_hash(&self) -> bool {
        self.has_script || self.file().exists() || !self.legacy_path().is_file()
    }

    /// Lê sem gravar: o que o roteiro novo descarta só sai do disco no próximo `update`.
    pub fn load(&self) -> Result<Loaded> {
        let mut progress = self.stored()?;
        let mut discarded = None;
        if progress.script_hash != self.script_hash {
            let had_work = progress.marks != Marks::default()
                || progress.before.marks != Marks::default()
                || !progress.notes.is_empty();
            progress.marks = Marks::default();
            progress.before.marks = Marks::default();
            progress.notes.clear();
            progress.script_hash = self.script_hash.clone();
            discarded = had_work.then_some(DISCARDED);
        }
        Ok(Loaded {
            progress,
            discarded,
        })
    }

    fn stored(&self) -> Result<Progress> {
        let path = self.file();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Progress::default());
            }
            Err(error) => return Err(unreadable(&path, &error.into())),
        };
        yaml::parse(&text)
            .and_then(|value| parse_progress(&value))
            .map_err(|error| unreadable(&path, &error))
    }

    /// Lê, muda e grava sob a trava do caso; com erro em `change`, nada é gravado.
    pub fn update(&self, change: impl FnOnce(&mut Progress) -> Result<()>) -> Result<Loaded> {
        let _lock = self.lock()?;
        let mut loaded = self.load()?;
        change(&mut loaded.progress)?;
        let folder = self.folder();
        fs::create_dir_all(&folder)
            .with_context(|| format!("não foi possível criar {}", folder.display()))?;
        safe_write::write(&self.file(), yaml::emit(&progress_value(&loaded.progress)))?;
        Ok(loaded)
    }

    fn lock(&self) -> Result<Lock> {
        let folder = std::path::absolute(self.folder())?;
        let mut name = sha256_hex(folder.to_string_lossy().as_bytes());
        name.truncate(LOCK_NAME_LENGTH);
        Lock::acquire(&self.locks, &name).map_err(|_| anyhow!(LOCK_BUSY))
    }

    /// Anexos na ordem da lista; o arquivo do caminho antigo, com conteúdo, vem primeiro.
    pub fn attachments(&self, progress: &Progress) -> Vec<Listed> {
        let path = self.legacy_path();
        let has_content = fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() > 0);
        let legacy = has_content.then(|| Listed {
            attachment: Attachment {
                stage: Stage::After,
                file: self.name.clone(),
                origin: Origin::User,
                sha256: String::new(),
            },
            path,
            legacy: true,
        });
        let stored = progress.attachments.iter().map(|attachment| Listed {
            path: self.stage_folder(attachment.stage).join(&attachment.file),
            attachment: attachment.clone(),
            legacy: false,
        });
        legacy.into_iter().chain(stored).collect()
    }
}

fn unreadable(path: &Path, reason: &anyhow::Error) -> anyhow::Error {
    anyhow!(
        "{} ilegível: {reason:#}; corrija ou apague o arquivo; nada foi gravado",
        path.display()
    )
}

/// Valor de `key`, ou o vazio do tipo quando a chave falta.
fn text_of(map: &Map<String, Value>, key: &str) -> Result<String> {
    match map.get(key) {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => bail!("'{key}' deve ser um texto"),
    }
}

fn map_of(value: Option<&Value>, name: &str) -> Result<Map<String, Value>> {
    match value {
        None => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(Value::String(text)) if text.is_empty() => Ok(Map::new()),
        Some(_) => bail!("'{name}' fora do formato"),
    }
}

fn marks_of(map: &Map<String, Value>) -> Result<Marks> {
    let cell = text_of(map, "marks")?;
    Marks::parse_cell(&cell).with_context(|| format!("marcas inválidas: '{cell}'"))
}

fn parse_progress(value: &Value) -> Result<Progress> {
    let map = map_of(Some(value), FILE)?;
    let before = map_of(map.get("before"), "before")?;
    let notes = map_of(map.get("notes"), "notes")?;
    let attachments = match map.get("attachments") {
        None => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(parse_attachment).collect::<Result<_>>()?,
        Some(_) => bail!("'attachments' deve ser uma lista"),
    };
    Ok(Progress {
        script_hash: text_of(&map, "script_hash")?,
        before: Before {
            marks: marks_of(&before)?,
            missing_reason: text_of(&before, "missing_reason")?,
        },
        marks: marks_of(&map)?,
        notes: notes
            .keys()
            .map(|item| Ok((item.clone(), text_of(&notes, item)?)))
            .collect::<Result<_>>()?,
        attachments,
        retest_reason: text_of(&map, "retest_reason")?,
    })
}

fn parse_attachment(value: &Value) -> Result<Attachment> {
    let map = map_of(Some(value), "attachments")?;
    let (stage, origin) = (text_of(&map, "stage")?, text_of(&map, "origin")?);
    let file = text_of(&map, "file")?;
    if file.is_empty() || file == "." || file == ".." || file.contains(['/', '\\']) {
        bail!("nome de anexo inválido: '{file}'");
    }
    Ok(Attachment {
        stage: Stage::parse(&stage).with_context(|| format!("etapa desconhecida: '{stage}'"))?,
        origin: Origin::parse(&origin)
            .with_context(|| format!("origem desconhecida: '{origin}'"))?,
        file,
        sha256: text_of(&map, "sha256")?,
    })
}

fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn progress_value(progress: &Progress) -> Value {
    let attachments = progress.attachments.iter().map(|attachment| {
        object([
            ("stage", attachment.stage.as_str().into()),
            ("file", attachment.file.as_str().into()),
            ("origin", attachment.origin.as_str().into()),
            ("sha256", attachment.sha256.as_str().into()),
        ])
    });
    let notes = progress
        .notes
        .iter()
        .map(|(item, note)| (item.clone(), Value::from(note.as_str())));
    object([
        ("script_hash", progress.script_hash.as_str().into()),
        (
            "before",
            object([
                ("marks", progress.before.marks.cell().into()),
                (
                    "missing_reason",
                    progress.before.missing_reason.as_str().into(),
                ),
            ]),
        ),
        ("marks", progress.marks.cell().into()),
        ("notes", Value::Object(notes.collect())),
        ("attachments", Value::Array(attachments.collect())),
        ("retest_reason", progress.retest_reason.as_str().into()),
    ])
}
