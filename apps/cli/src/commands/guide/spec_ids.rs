//! IDs da spec refinada, com a seção, a obrigatoriedade e as tarefas que os cobrem (SPEC-113,
//! RF-11). Só leitura.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;

use anyhow::Result;
use serde_json::{json, Value};

use crate::commands::guide::report::Report;
use crate::commands::guide::{joined_or_dash, QUERY_DONE};
use crate::commands::plan::{bracket_ids, id_list, plan_tasks, Workspace};
use crate::commands::spec::spec_item_ids;
use crate::commands::task::{task_entries, task_id_of, TaskDoc};
use crate::commands::task_cancel::cancelled_status;
use crate::harness::Harness;
use crate::support::markdown_section;

type Coverage = BTreeMap<String, BTreeSet<String>>;

pub(crate) fn report(harness: &Harness, spec_id: &str) -> Result<Report> {
    let workspace = Workspace::new(harness.clone());
    let spec = workspace.find_spec(spec_id)?;
    let required = workspace.spec_ids(&spec)?;
    let coverage = coverage(&workspace, harness, spec_id)?;
    let mut items: Vec<Value> = Vec::new();
    let mut lines = vec![format!("IDs de {spec_id}:")];
    for (id, section) in ids_by_section(&fs::read_to_string(&spec)?) {
        let tasks: Vec<String> = coverage.get(&id).into_iter().flatten().cloned().collect();
        let required = required.contains(&id);
        let need = if required {
            "obrigatório"
        } else {
            "não obrigatório"
        };
        lines.push(format!(
            "- {id} ({section}, {need}): {}",
            joined_or_dash(&tasks)
        ));
        items.push(json!({"id": id, "secao": section, "obrigatorio": required, "tarefas": tasks}));
    }
    let report = Report::new(QUERY_DONE).field("ids", items);
    Ok(lines.into_iter().fold(report, Report::line))
}

/// IDs na ordem das seções; o repetido fica na primeira em que aparece.
fn ids_by_section(content: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for title in section_titles(content) {
        let section = markdown_section(content, title).unwrap_or_default();
        for id in spec_item_ids(&section) {
            if !found.iter().any(|(known, _)| *known == id) {
                found.push((id, title.to_string()));
            }
        }
    }
    found
}

fn section_titles(content: &str) -> Vec<&str> {
    let mut in_code = false;
    let mut titles = Vec::new();
    for line in content.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if let Some(title) = line.strip_prefix("## ").filter(|_| !in_code) {
            titles.push(title);
        }
    }
    titles
}

/// Tarefas de cada ID: as já criadas e as linhas do plano, sem as canceladas.
fn coverage(workspace: &Workspace, harness: &Harness, spec_id: &str) -> Result<Coverage> {
    let mut coverage = Coverage::new();
    let mut cancelled: BTreeSet<String> = BTreeSet::new();
    let dir = harness.path("tasks")?.join(spec_id);
    let files = if dir.is_dir() {
        task_entries(&dir)?
    } else {
        Vec::new()
    };
    for file in files {
        let doc = TaskDoc::at(&file);
        let task = task_id_of(&file);
        if doc.get("status").unwrap_or_default() == cancelled_status(harness) {
            cancelled.insert(task);
            continue;
        }
        let covers = bracket_ids(&doc.get("covers").unwrap_or_default());
        add(&mut coverage, &task, covers);
    }
    let plan = workspace.plan_path(spec_id)?;
    if plan.is_file() {
        let rows = plan_tasks(&fs::read_to_string(&plan)?, &HashMap::new());
        for row in rows.iter().filter(|row| !cancelled.contains(&row.id)) {
            add(&mut coverage, &row.id, id_list(&row.covers));
        }
    }
    Ok(coverage)
}

fn add(coverage: &mut Coverage, task: &str, ids: Vec<String>) {
    for id in ids {
        coverage.entry(id).or_default().insert(task.to_string());
    }
}
