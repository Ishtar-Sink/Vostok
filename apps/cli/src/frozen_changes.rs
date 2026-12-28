//! `mudancas.json`, o registro das mudanças gravado na conclusão da tarefa. Na tarefa reaberta, ele
//! soma a entrega anterior, que o relatório novo não vê mais depois do commit (SPEC-110, RF-24).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::changes;
use crate::harness::Harness;

const FILE: &str = "mudancas.json";
/// Marca do arquivo que a correção não tocou: o commit dela não o leva.
const EARLIER: &str = "earlier";

/// Grava as mudanças da tarefa que termina, somadas às da conclusão anterior dela.
pub(crate) fn write(harness: &Harness, ids: (&str, &str), folder: &Path) -> Result<()> {
    let mut report = changes::report(harness, ids.0, ids.1)?;
    let path = folder.join(FILE);
    if let Some(previous) = previous(&path) {
        merge(&harness.path("root")?, &mut report, &previous)?;
    }
    report["frozen"] = json!(true);
    fs::write(
        &path,
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )
    .with_context(|| format!("não foi possível gravar {}", path.display()))
}

/// O registro anterior com arquivos; o ausente e o ilegível são regravados, como na primeira conclusão.
fn previous(path: &Path) -> Option<Value> {
    let report: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    (!files_of(&report).is_empty()).then_some(report)
}

fn files_of(report: &Value) -> &[Value] {
    report["files"].as_array().map_or(&[], Vec::as_slice)
}

fn path_of(file: &Value) -> &str {
    file["path"].as_str().unwrap_or_default()
}

fn merge(root: &Path, report: &mut Value, previous: &Value) -> Result<()> {
    if report["base"].is_null() {
        report["base"] = previous["base"].clone();
    }
    let base = report["base"].as_str().unwrap_or_default().to_string();
    let mut files: BTreeMap<String, Value> = BTreeMap::new();
    for file in files_of(previous) {
        let kept = earlier_entry(root, &base, file)?;
        files.insert(path_of(file).to_string(), kept);
    }
    for file in files_of(report) {
        files.insert(path_of(file).to_string(), file.clone());
    }
    let total = |key: &str| -> u64 { files.values().filter_map(|file| file[key].as_u64()).sum() };
    report["added"] = json!(total("added"));
    report["removed"] = json!(total("removed"));
    report["reason"] = Value::Null;
    report["files"] = files.into_values().collect();
    Ok(())
}

/// Arquivo que só a entrega anterior mudou: segue como estava ou, desfeito pela correção, sem linhas.
fn earlier_entry(root: &Path, base: &str, file: &Value) -> Result<Value> {
    let mut entry = file.clone();
    if differs(root, base, path_of(file))? {
        entry[EARLIER] = json!(true);
        return Ok(entry);
    }
    for key in ["added", "removed"] {
        entry[key] = json!(0);
    }
    for key in ["hunks", "notes"] {
        entry[key] = json!([]);
    }
    if let Some(fields) = entry.as_object_mut() {
        fields.remove(EARLIER);
    }
    Ok(entry)
}

/// O arquivo ainda não é o da base. Sem resposta do git, a entrada fica como estava.
fn differs(root: &Path, base: &str, path: &str) -> Result<bool> {
    let (code, _) = changes::git(root, &["diff", "--quiet", base, "--", path])?;
    Ok(code != 0)
}
