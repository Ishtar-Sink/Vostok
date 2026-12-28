//! Validação e registro do detalhamento (SPEC-109, RF-05 a RF-07).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::super::oracle::{self, definition};
use super::super::task::{layout, status_of, task_id_of, EvidenceNames, TaskDoc, Tasks};
use super::super::task_documents;
use super::{open_dependencies, personas_and_model};
use crate::support::{
    config_get, frontmatter_get, markdown_section, markdown_subsection, template_leftovers,
};

const DETAIL_STEP: &str = "detalhamento";
const EARLY_STEP: &str = "detalhamento antecipado";
const RECORD_SECTION: &str = "Registro de execução";
const PARTIAL_LINE: &str = "Parcial";

fn spec_status(tasks: &Tasks, spec: &str) -> Result<String> {
    let files = crate::commands::project::spec_files(&tasks.harness, spec)?;
    let Some(file) = files.first() else {
        bail!("spec refinada {spec} não encontrada");
    };
    frontmatter_get(file, "status")
}

fn spec_cfg(tasks: &Tasks, key: &str) -> Result<String> {
    config_get(&tasks.harness.config_file("specs.yml"), key)
}

fn require_status(tasks: &Tasks, spec: &str, accepted: &[&str]) -> Result<()> {
    let status = spec_status(tasks, spec)?;
    let names: Vec<String> = accepted
        .iter()
        .map(|key| spec_cfg(tasks, key))
        .collect::<Result<_>>()?;
    if !names.contains(&status) {
        let list: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
        bail!(
            "a spec {spec} está com status '{status}'; use com a spec {}",
            list.join(" ou ")
        );
    }
    Ok(())
}

/// Arquivos de detalhamento da tarefa em pasta que ainda têm variáveis, na ordem de execução.
fn files_with_variables(file: &Path) -> Result<Vec<String>> {
    let doc = TaskDoc::at(file);
    if !doc.folder() {
        return Ok(vec![]);
    }
    Ok(task_documents::detail_files()
        .into_iter()
        .filter(|name| {
            let text = fs::read_to_string(doc.part(name)).unwrap_or_default();
            !template_leftovers(&text).is_empty()
        })
        .collect())
}

/// Recusas que a tarefa antiga, detalhada agora, passa a ter antes de ganhar a marca do oráculo.
fn oracle_errors(tasks: &Tasks, file: &Path) -> Result<Vec<String>> {
    let doc = TaskDoc::at(file);
    if !doc.folder() || status_of(file) != tasks.status.pending || already_detailed(file) {
        return Ok(vec![]);
    }
    let content = doc.text()?;
    if definition::is_marked(&content) {
        return Ok(vec![]);
    }
    let section = tasks.cfg("evidence_subsection")?;
    let text = markdown_subsection(&content, &tasks.cfg("execution_section")?, &section)
        .unwrap_or_default();
    let id = task_id_of(file);
    let kinds = tasks.evidence_kinds();
    let errors = definition::errors(&text, &section, &kinds, definition::Scope::Implicit);
    Ok(errors
        .into_iter()
        .map(|error| format!("{id}: {error}"))
        .collect())
}

/// Valida as tarefas como o `vostok plan approve validate`, aceitando a spec antes do `mark-planned`.
pub(super) fn validate(tasks: &Tasks, spec: &str, ids: &[String]) -> Result<()> {
    require_status(tasks, spec, &["status.approved", "status.planned"])?;
    let mut errors = Vec::new();
    for id in ids {
        let file = tasks.find_task(spec, id)?;
        errors.extend(tasks.errors_of(spec, &file, EvidenceNames::Normalizable)?);
        errors.extend(oracle_errors(tasks, &file)?);
        let pending = files_with_variables(&file)?;
        if !pending.is_empty() {
            println!("{PARTIAL_LINE}: {id}: {}", pending.join(", "));
        }
    }
    if !errors.is_empty() {
        bail!("as tarefas de {spec} têm problemas:\n{}", errors.join("\n"));
    }
    println!("Tarefas válidas: {}", ids.join(", "));
    Ok(())
}

/// Lê só o `registro.md`: o texto montado da tarefa traria o passo a passo, que pode citar a etapa.
fn already_detailed(file: &Path) -> bool {
    let doc = TaskDoc::at(file);
    let record = if doc.folder() {
        fs::read_to_string(doc.part(&layout().record)).unwrap_or_default()
    } else {
        fs::read_to_string(file).unwrap_or_default()
    };
    markdown_section(&record, RECORD_SECTION)
        .map(|section| {
            section.lines().any(|line| {
                line.split('|')
                    .map(str::trim)
                    .any(|cell| cell == DETAIL_STEP || cell == EARLY_STEP)
            })
        })
        .unwrap_or(false)
}

fn refusal(tasks: &Tasks, spec: &str, id: &str, file: &Path, early: bool) -> Option<String> {
    let pending = &tasks.status.pending;
    let status = status_of(file);
    if &status != pending {
        return Some(format!(
            "{id}: status '{status}'; só tarefas '{pending}' são detalhadas"
        ));
    }
    if already_detailed(file) {
        return Some(format!(
            "{id}: a tarefa já foi detalhada; para mudá-la, use a skill adjust-task"
        ));
    }
    let open = open_dependencies(&tasks.tasks_root.join(spec), file, &tasks.harness);
    if !early && !open.is_empty() {
        let list: Vec<String> = open
            .iter()
            .map(|(dep, st)| format!("{dep} ({st})"))
            .collect();
        return Some(format!(
            "{id}: depende de {} fora de done; para detalhar antes, a pedido do usuário, use --antecipado",
            list.join(", ")
        ));
    }
    None
}

pub(crate) fn record_one(tasks: &Tasks, spec: &str, file: &Path) -> Result<()> {
    let refused = oracle_errors(tasks, file)?;
    if !refused.is_empty() {
        bail!("nenhum detalhamento registrado:\n{}", refused.join("\n"));
    }
    let first_detail = !already_detailed(file);
    let (content, renames) = tasks.evidence_renames(file)?;
    if !renames.is_empty() {
        TaskDoc::at(file).write_text(&content)?;
    }
    let open = open_dependencies(&tasks.tasks_root.join(spec), file, &tasks.harness);
    let (step, detail) = if open.is_empty() {
        let profile = crate::models::task_profile(&tasks.harness, file);
        let (personas, model) = personas_and_model(tasks, &profile)?;
        (DETAIL_STEP, format!("{personas}; modelo {model}"))
    } else {
        let ids: Vec<String> = open.into_iter().map(|(dep, _)| dep).collect();
        (
            EARLY_STEP,
            format!("dependências pendentes: {}", ids.join(", ")),
        )
    };
    tasks.append_record_row(file, step, &tasks.status.pending, &detail)?;
    tasks.store_hash(file)?;
    if first_detail {
        oracle::mark(file)?;
    }
    Ok(())
}

/// Registra o detalhamento de todas as tarefas ou de nenhuma, sem contar ajuste (RN-03).
pub(super) fn record(tasks: &Tasks, spec: &str, ids: &[String], early: bool) -> Result<()> {
    require_status(tasks, spec, &["status.planned"])?;
    let mut files = Vec::new();
    let mut problems = Vec::new();
    for id in ids {
        let file = tasks.find_task(spec, id)?;
        match refusal(tasks, spec, id, &file, early) {
            Some(problem) => problems.push(problem),
            None => {
                problems.extend(tasks.errors_of(spec, &file, EvidenceNames::Normalizable)?);
                problems.extend(oracle_errors(tasks, &file)?);
            }
        }
        files.push((id, file));
    }
    if !problems.is_empty() {
        bail!("nenhum detalhamento registrado:\n{}", problems.join("\n"));
    }
    for (id, file) in files {
        record_one(tasks, spec, &file)?;
        println!("Detalhamento registrado em {id}: {}", file.display());
    }
    Ok(())
}
