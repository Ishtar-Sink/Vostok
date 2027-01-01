//! Definição dos oráculos congelada na aprovação e recusa do afrouxamento sob o aval (SPEC-110,
//! RF-19 e RF-20).

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use super::definition::{self, Oracle, ORACLE_FIELD};
use super::verdict::FOLDER;
use crate::commands::autonomy::level::{self, Standing};
use crate::commands::autonomy::level_story;
use crate::commands::autonomy::record::Target;
use crate::commands::evidence_tests::{self, TESTS_FIELD};
use crate::commands::quick::task_ref;
use crate::commands::task::{EvidenceEntry, EvidenceKinds, TaskDoc, Tasks};
use crate::support::{sha256_hex, snippets_of};

const APPROVED_FILE: &str = "aprovado.json";
const HASH_FIELD: &str = "oracle_hash";
const SNIPPET_FIELD: &str = "Trecho";
const FAILURE_FIELD: &str = "Falha";

/// Quanto a máquina confere a evidência, do mais fraco ao mais forte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    Human,
    WithCompanion,
    Always,
}

/// O que uma evidência promete, como está escrito na tarefa.
struct Definition {
    arquivo: String,
    tipo: String,
    oraculo: Option<String>,
    testes: Option<String>,
    trecho: Option<String>,
    falha: Option<String>,
}

impl Definition {
    fn of(entry: &EvidenceEntry) -> Definition {
        let field = |name: &str| entry.fields.get(name).cloned();
        Definition {
            arquivo: file_name(&entry.name),
            tipo: entry.kind.clone(),
            oraculo: field(ORACLE_FIELD),
            testes: field(TESTS_FIELD),
            trecho: field(SNIPPET_FIELD),
            falha: field(FAILURE_FIELD),
        }
    }

    fn from_json(value: &Value) -> Definition {
        let field = |name: &str| value[name].as_str().map(str::to_string);
        Definition {
            arquivo: field("arquivo").unwrap_or_default(),
            tipo: field("tipo").unwrap_or_default(),
            oraculo: field("oraculo"),
            testes: field("testes"),
            trecho: field("trecho"),
            falha: field("falha"),
        }
    }

    fn json(&self) -> Value {
        json!({
            "arquivo": self.arquivo,
            "tipo": self.tipo,
            "oraculo": self.oraculo,
            "testes": self.testes,
            "trecho": self.trecho,
            "falha": self.falha,
        })
    }

    /// Pelo oráculo sem e com o acompanhante. Declaração fora do formato conta como `Always`:
    /// a máquina a recusa em vez de passar ao usuário.
    fn strength(&self, kinds: &EvidenceKinds) -> Strength {
        let fields: HashMap<String, String> =
            [(ORACLE_FIELD, &self.oraculo), (TESTS_FIELD, &self.testes)]
                .into_iter()
                .filter_map(|(name, value)| Some((name.to_string(), value.clone()?)))
                .collect();
        let entry = EvidenceEntry {
            name: self.arquivo.clone(),
            kind: self.tipo.clone(),
            rest: String::new(),
            fields,
        };
        let class = definition::class_of(&entry, kinds);
        let human = |companion| {
            definition::oracle_of(&entry, class, companion).ok() == Some(Oracle::Humano)
        };
        match (human(false), human(true)) {
            (false, _) => Strength::Always,
            (true, false) => Strength::WithCompanion,
            (true, true) => Strength::Human,
        }
    }

    /// Cada ponto em que `current` prova menos que o aprovado.
    fn loosened_by(&self, current: &Definition, kinds: &EvidenceKinds) -> Vec<String> {
        let mut items = Vec::new();
        if current.strength(kinds) < self.strength(kinds) {
            let manual = &kinds.manual;
            items.push(if current.tipo == *manual && self.tipo != *manual {
                format!("o tipo passou de {} a {manual}", self.tipo)
            } else {
                format!("o {ORACLE_FIELD} passou a humano")
            });
        }
        let trecho = missing(&self.trecho, &current.trecho, snippets_of);
        items.extend(
            trecho
                .iter()
                .map(|text| format!("texto retirado do {SNIPPET_FIELD}: `{text}`")),
        );
        let falha = missing(&self.falha, &current.falha, snippets_of);
        items.extend(
            falha
                .iter()
                .map(|text| format!("texto retirado da {FAILURE_FIELD}: `{text}`")),
        );
        let testes = missing(&self.testes, &current.testes, evidence_tests::cited);
        items.extend(
            testes
                .iter()
                .map(|name| format!("teste retirado do {TESTS_FIELD}: `{name}`")),
        );
        items
            .into_iter()
            .map(|item| format!("{}: {item}", self.arquivo))
            .collect()
    }
}

fn missing(
    approved: &Option<String>,
    current: &Option<String>,
    split: fn(&str) -> Vec<String>,
) -> Vec<String> {
    let texts = |value: &Option<String>| split(value.as_deref().unwrap_or_default());
    let kept = texts(current);
    texts(approved)
        .into_iter()
        .filter(|text| !kept.contains(text))
        .collect()
}

fn file_name(name: &str) -> String {
    Path::new(name).file_name().map_or_else(
        || name.to_string(),
        |file| file.to_string_lossy().into_owned(),
    )
}

fn current(tasks: &Tasks, file: &Path) -> Result<Vec<Definition>> {
    let entries = tasks.evidence_entries(&TaskDoc::at(file).text()?)?;
    Ok(entries.iter().map(Definition::of).collect())
}

fn serialized(definitions: &[Definition]) -> Result<String> {
    let list: Vec<Value> = definitions.iter().map(Definition::json).collect();
    Ok(format!("{}\n", serde_json::to_string_pretty(&list)?))
}

fn approved_path(tasks: &Tasks, file: &Path) -> Result<PathBuf> {
    Ok(tasks.evidence_dir(file)?.join(FOLDER).join(APPROVED_FILE))
}

fn frozen_hash(file: &Path) -> Option<String> {
    TaskDoc::at(file).get(HASH_FIELD).ok()
}

/// Sem o campo nem o arquivo não há aprovação congelada: tarefa sem a marca ou aprovada antes disto.
/// O arquivo sem o campo conta, para apagar o campo não desligar a trava.
fn is_frozen(tasks: &Tasks, file: &Path) -> Result<bool> {
    if frozen_hash(file).is_some() {
        return Ok(true);
    }
    let doc = TaskDoc::at(file);
    Ok(definition::is_marked(&doc.text()?) && approved_path(tasks, file)?.is_file())
}

fn store(tasks: &Tasks, file: &Path) -> Result<()> {
    let text = serialized(&current(tasks, file)?)?;
    let path = approved_path(tasks, file)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    }
    crate::safe_write::write(&path, &text)?;
    TaskDoc::at(file).put(HASH_FIELD, &sha256_hex(text.as_bytes()))
}

/// Guarda, na aprovação, a definição que a máquina vai conferir.
pub(crate) fn freeze(tasks: &Tasks, file: &Path) -> Result<()> {
    let doc = TaskDoc::at(file);
    if !doc.folder() || !definition::is_marked(&doc.text()?) {
        return Ok(());
    }
    store(tasks, file)
}

/// Congela de novo depois do ajuste registrado, para a máquina voltar a conferir.
pub(crate) fn refreeze(tasks: &Tasks, file: &Path) -> Result<()> {
    if !is_frozen(tasks, file)? {
        return Ok(());
    }
    store(tasks, file)
}

/// `<SPEC_ID> <TASK_ID>` pelo caminho da pasta; a avulsa é um ID só.
pub(super) fn ids_of(file: &Path) -> (String, String) {
    let name = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let task = name(Some(file));
    if task_ref::is_quick_folder(file) {
        return (task.clone(), task);
    }
    (name(file.parent()), task)
}

fn changed_since_approval(tasks: &Tasks, file: &Path) -> Result<bool> {
    if !is_frozen(tasks, file)? {
        return Ok(false);
    }
    let text = serialized(&current(tasks, file)?)?;
    Ok(frozen_hash(file) != Some(sha256_hex(text.as_bytes())))
}

/// A recusa da conferência quando a definição não é mais a aprovada.
pub(crate) fn check(tasks: &Tasks, file: &Path) -> Result<Option<String>> {
    if !changed_since_approval(tasks, file)? {
        return Ok(None);
    }
    let (spec, task) = ids_of(file);
    let ids = task_ref::joined(&spec, &task, " ");
    Ok(Some(format!(
        "a definição dos oráculos mudou desde a aprovação; a máquina não conferiu. Registre o ajuste: vostok task adjust record {ids} \"<resumo>\""
    )))
}

/// O limite de decisões e a regra mudada param o agente, não devolvem a ele o poder de afrouxar.
fn counts_as_aval(standing: &Standing) -> bool {
    matches!(
        standing,
        Standing::Active | Standing::LimitReached | Standing::RuleChanged
    )
}

pub(super) fn under_aval(tasks: &Tasks, file: &Path) -> Result<bool> {
    let (spec, task) = ids_of(file);
    let story = level_story::of_task(&tasks.harness, &spec, &task);
    let target = Target::Task {
        spec: spec.clone(),
        task,
    };
    for target in [Some(target), story].into_iter().flatten() {
        if counts_as_aval(&level::standing(&tasks.harness, &target)?) {
            return Ok(true);
        }
    }
    if task_ref::is_quick_id(&spec) {
        return Ok(false);
    }
    // spec sem arquivo não tem aval; o erro dela não é desta recusa
    Ok(level::standing(&tasks.harness, &Target::Spec(spec))
        .is_ok_and(|standing| counts_as_aval(&standing)))
}

/// O `aprovado.json` só vale se for o da aprovação: em outro clone ele não vem.
fn approved_definitions(tasks: &Tasks, file: &Path) -> Result<Option<Vec<Definition>>> {
    let path = approved_path(tasks, file)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("não foi possível ler {}", path.display()))
        }
    };
    if frozen_hash(file).as_deref() != Some(sha256_hex(text.as_bytes()).as_str()) {
        return Ok(None);
    }
    let list: Vec<Value> = serde_json::from_str(&text)
        .with_context(|| format!("JSON inválido em {}", path.display()))?;
    Ok(Some(list.iter().map(Definition::from_json).collect()))
}

fn loosened(tasks: &Tasks, file: &Path) -> Result<Vec<String>> {
    if !changed_since_approval(tasks, file)? {
        return Ok(Vec::new());
    }
    let Some(approved) = approved_definitions(tasks, file)? else {
        return Ok(vec![
            "sem o aprovado.json da aprovação, não dá para conferir se a definição afrouxou".into(),
        ]);
    };
    let now = current(tasks, file)?;
    let kinds = tasks.evidence_kinds();
    Ok(approved
        .iter()
        .flat_map(
            |old| match now.iter().find(|new| new.arquivo == old.arquivo) {
                Some(new) => old.loosened_by(new, &kinds),
                None => vec![format!("{}: evidência retirada ou renomeada", old.arquivo)],
            },
        )
        .collect())
}

/// O problema da aprovação sob o aval; o afrouxamento autorizado já está no congelado.
pub(crate) fn approval_problem(tasks: &Tasks, file: &Path) -> Result<Option<String>> {
    if !is_frozen(tasks, file)? || !under_aval(tasks, file)? {
        return Ok(None);
    }
    let items = loosened(tasks, file)?;
    if items.is_empty() {
        return Ok(None);
    }
    let (spec, task) = ids_of(file);
    let ids = task_ref::joined(&spec, &task, " ");
    Ok(Some(format!(
        "a definição afrouxa a prova aprovada ({}); sob o aval, pergunte ao usuário e registre com as palavras dele: vostok task adjust record {ids} \"<resumo>\" --weaken-oracle \"<palavras do usuário>\"",
        items.join("; ")
    )))
}

/// Resumo do ajuste a registrar; sob o aval, afrouxar só passa com as palavras do usuário.
pub(crate) fn guard(
    tasks: &Tasks,
    file: &Path,
    summary: &str,
    words: Option<&str>,
) -> Result<String> {
    if !is_frozen(tasks, file)? || !under_aval(tasks, file)? {
        return Ok(summary.to_string());
    }
    let items = loosened(tasks, file)?;
    if items.is_empty() {
        return Ok(summary.to_string());
    }
    match words.map(str::trim).filter(|words| !words.is_empty()) {
        Some(words) => Ok(format!("{summary}; afrouxamento autorizado: \"{words}\"")),
        None => bail!(
            "o ajuste afrouxa a prova aprovada; sob o aval, nada foi registrado. Pergunte ao usuário e, com a resposta, use vostok task adjust record com --weaken-oracle \"<palavras do usuário>\":\n- {}",
            items.join("\n- ")
        ),
    }
}
