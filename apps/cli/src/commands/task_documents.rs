//! Documentos da tarefa: executivo e técnico nos dois formatos, e o `entrega.md` só no novo
//! (SPEC-130, RF-01, RF-05, RF-11).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::finalize::TaskFiles;
use super::subtask::definition::SUBTASKS;
use super::task::{is_task_folder, layout, task_id_of, TaskDoc};
use super::task_delivery::{self, DELIVERY_FILE};
use super::task_flow::{is_lean, state_is_lean};
use crate::harness::Harness;
use crate::support::{markdown_subsection, sha256_hex, template_leftovers};

/// Subseção do `execucao.md` com as decisões da tarefa.
pub(crate) const DECISIONS: &str = "Decisões";
/// Título que envolve o texto para a busca da subseção; a finalização não fixa o layout da tarefa.
const EXECUTION: &str = "Execução";
const DELIVERY_HEADING: &str = "Entrega";

/// Subseções do `execucao.md`. Um título fora desta lista some quando a CLI regrava a tarefa.
pub(crate) fn is_execution_heading(heading: &str) -> bool {
    matches!(heading, "Ler" | "Mudar" | DECISIONS | "Passos" | SUBTASKS)
}

/// Instrução do `vostok task describe` no formato antigo.
const DESCRIBE_GUIDE: &str = "Escreva <EXECUTIVE> para quem não é técnico: o que a tarefa entregou e por que importa, sem código. Escreva <TECHNICAL> para quem mantém o código: o que mudou em cada arquivo, as decisões e como foi verificado. Descreva o que foi feito, a partir do material abaixo, sem copiar os passos.";

/// Campo do estado com o hash de cada documento no início da tarefa, e o arquivo.
fn document_files() -> [(&'static str, &'static str); 2] {
    let layout = layout();
    [
        ("executive_hash", &layout.executive),
        ("technical_hash", &layout.technical),
    ]
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("não foi possível ler {}", path.display()))
}

fn document_names() -> Vec<String> {
    document_files().map(|(_, name)| name.to_string()).to_vec()
}

/// Arquivos que a criação da tarefa grava. A entrega só existe depois da execução (RF-06).
pub(crate) fn template_names() -> Vec<String> {
    let layout = layout();
    let mut names = vec![
        layout.state.clone(),
        layout.record.clone(),
        layout.execution.clone(),
        layout.verification.clone(),
        layout.criteria.clone(),
    ];
    names.extend(document_names());
    names
}

/// Instrução do `vostok task describe`: o que escrever ao fim da tarefa.
pub(crate) fn guide(harness: &Harness, task: &Path) -> Result<String> {
    if is_lean(task)? {
        return task_delivery::guide(harness);
    }
    let layout = layout();
    let (executive, technical) = if is_task_folder(task) {
        (
            format!("`{}`", layout.executive),
            format!("`{}`", layout.technical),
        )
    } else {
        (
            format!("a subseção \"{}\"", layout.executive_heading),
            format!("a subseção \"{}\"", layout.technical_heading),
        )
    };
    Ok(DESCRIBE_GUIDE
        .replace("<EXECUTIVE>", &executive)
        .replace("<TECHNICAL>", &technical))
}

/// Subseção "Decisões" do texto do `execucao.md`; nada sem ela, vazia ou por preencher.
pub(crate) fn decisions(execution: &str) -> Option<String> {
    markdown_subsection(
        &format!("## {EXECUTION}\n{execution}"),
        EXECUTION,
        DECISIONS,
    )
    .map(|text| text.trim().to_string())
    .filter(|text| !text.is_empty() && template_leftovers(text).is_empty())
}

/// Arquivos que o detalhamento preenche, na ordem de execução.
pub(crate) fn detail_files() -> Vec<String> {
    let layout = layout();
    let mut names = vec![
        layout.execution.clone(),
        layout.verification.clone(),
        layout.criteria.clone(),
    ];
    names.extend(document_names());
    names
}

/// Problemas dos documentos escritos no detalhamento.
pub(crate) fn detail_errors(task: &Path, running: bool) -> Result<Vec<String>> {
    let id = task_id_of(task);
    let mut errors = Vec::new();
    for (_, name) in document_files() {
        if !template_leftovers(&read(&task.join(name))?).is_empty() {
            errors.push(format!(
                "o documento {name} de {id} ainda está no template; escreva-o com o que a tarefa vai fazer"
            ));
        }
    }
    if !running && is_lean(task)? {
        errors.extend(task_delivery::early_error(task));
    }
    Ok(errors)
}

/// Problemas dos documentos na validação do plano, que só a tarefa nova confere: a variável por
/// preencher deixa a tarefa "em detalhamento".
pub(crate) fn plan_errors(task: &Path) -> Result<Vec<String>> {
    if !is_lean(task)? {
        return Ok(Vec::new());
    }
    let mut errors = Vec::new();
    for (_, name) in document_files() {
        let leftovers = template_leftovers(&read(&task.join(name))?);
        errors.extend(
            leftovers
                .into_iter()
                .map(|(line, text)| format!("variável sem preencher: {line}:{text}")),
        );
    }
    errors.extend(task_delivery::early_error(task));
    Ok(errors)
}

/// Documentos com o hash guardado no início, para o `finish` exigir que mudem. A tarefa nova os
/// escreve uma vez só, no detalhamento.
pub(crate) fn hashed(task: &Path) -> Result<Vec<(&'static str, &'static str)>> {
    if is_lean(task)? {
        return Ok(Vec::new());
    }
    Ok(document_files().to_vec())
}

/// Impedimentos do `finish` pelos documentos: nome, detalhe e próximo comando.
pub(crate) fn finish_problems(
    harness: &Harness,
    spec: &str,
    task: &Path,
) -> Result<Vec<(&'static str, String, String)>> {
    if !is_task_folder(task) {
        return Ok(Vec::new());
    }
    let id = task_id_of(task);
    let problems = if is_lean(task)? {
        task_delivery::errors(harness, task)?
            .into_iter()
            .map(|error| format!("{id}: {error}"))
            .collect()
    } else {
        legacy_finish_problems(task, &id)?
    };
    let describe = format!("vostok task describe {spec} {id}");
    Ok(problems
        .into_iter()
        .map(|problem| ("documentos", problem, describe.clone()))
        .collect())
}

fn legacy_finish_problems(task: &Path, id: &str) -> Result<Vec<String>> {
    let doc = TaskDoc::at(task);
    let mut problems = Vec::new();
    for (key, name) in document_files() {
        let text = read(&doc.part(name))?;
        if !template_leftovers(&text).is_empty() {
            problems.push(format!("o documento {name} de {id} ainda está no template; escreva-o a partir de vostok task describe"));
        } else if doc.get(key).ok().as_deref() == Some(sha256_hex(text.as_bytes()).as_str()) {
            problems.push(format!("o documento {name} de {id} não foi enriquecido desde o início; enriqueça-o a partir de vostok task describe"));
        }
    }
    Ok(problems)
}

/// Linhas dos documentos na lista "Arquivos" do README.
pub(crate) fn links(task: &Path) -> Result<String> {
    let layout = layout();
    let mut links = format!(
        "- [{}]({})\n- [{}]({})",
        layout.executive_heading, layout.executive, layout.technical_heading, layout.technical
    );
    if is_lean(task)? && task_delivery::exists(task) {
        links.push_str(&format!("\n- [{DELIVERY_HEADING}]({DELIVERY_FILE})"));
    }
    Ok(links)
}

/// Texto de um arquivo da tarefa sem as linhas vazias das pontas, vazio sem o arquivo.
fn part(task: &Path, name: &str) -> String {
    let text = fs::read_to_string(task.join(name)).unwrap_or_default();
    text.trim_matches('\n').to_string()
}

fn is_lean_final(task: &Path, files: &TaskFiles) -> Result<bool> {
    state_is_lean(&task.join(&files.state))
}

/// Os dois textos da tarefa nos documentos finais: o que ela entregou e como.
pub(crate) fn final_texts(task: &Path, files: &TaskFiles) -> Result<[String; 2]> {
    let technical = part(task, &files.technical);
    if !is_lean_final(task, files)? {
        return Ok([part(task, &files.executive), technical]);
    }
    let decisions = decisions(&part(task, &files.execution))
        .map(|text| format!("\n\n**{DECISIONS}**\n\n{text}"))
        .unwrap_or_default();
    Ok([
        task_delivery::nested_text(task),
        format!("{technical}{decisions}"),
    ])
}

/// Título e texto de cada fonte da finalização.
pub(crate) fn source_texts(task: &Path, files: &TaskFiles) -> Result<Vec<(String, String)>> {
    let mut texts = vec![
        (
            files.executive_heading.clone(),
            part(task, &files.executive),
        ),
        (
            files.technical_heading.clone(),
            part(task, &files.technical),
        ),
    ];
    if is_lean_final(task, files)? {
        let decisions = decisions(&part(task, &files.execution)).unwrap_or_default();
        texts.push((
            DELIVERY_HEADING.to_string(),
            task_delivery::nested_text(task),
        ));
        texts.push((DECISIONS.to_string(), decisions));
    }
    Ok(texts)
}

/// Arquivos cujo texto a finalização leve cobra, na ordem de `final_texts`.
pub(crate) fn final_files(task: &Path, files: &TaskFiles) -> Result<[String; 2]> {
    let first = if is_lean_final(task, files)? {
        DELIVERY_FILE.to_string()
    } else {
        files.executive.clone()
    };
    Ok([first, files.technical.clone()])
}

/// Arquivos de texto que a API do painel entrega, sem a extensão.
#[cfg(feature = "painel")]
pub(crate) fn panel_files(task: &Path) -> Vec<&'static str> {
    let mut names = vec![
        "execucao",
        "verificacao",
        "criterios",
        "executivo",
        "tecnico",
    ];
    if task_delivery::exists(task) {
        names.push("entrega");
    }
    names.push("registro");
    names
}
