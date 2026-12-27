//! Documentos da tarefa em cada formato: `resumo.md` no novo, executivo e técnico no antigo
//! (SPEC-130, RF-01, RF-05, RF-11).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::bug::without_comments;
use super::finalize::{TaskFiles, NOT_APPLICABLE};
use super::task::{is_task_folder, layout, task_id_of, TaskDoc};
use super::task_flow::{is_lean, state_is_lean};
use super::task_summary::{self, DONE_PART, PLAN_PART, SUMMARY_FILE};
use crate::harness::Harness;
use crate::support::{markdown_subsection, sha256_hex, template_leftovers};

/// Subseção do `execucao.md` com as decisões da tarefa.
pub(crate) const DECISIONS: &str = "Decisões";
/// Título que envolve o texto para a busca da subseção; a finalização não fixa o layout da tarefa.
const EXECUTION: &str = "Execução";
const SUMMARY_HEADING: &str = "Resumo";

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

/// Documentos do formato, depois dos arquivos que as duas pastas têm.
fn document_names(lean: bool) -> Vec<String> {
    if lean {
        return vec![SUMMARY_FILE.to_string()];
    }
    document_files().map(|(_, name)| name.to_string()).to_vec()
}

/// Arquivos que a criação da tarefa grava, pelo formato do template do estado em `dir`.
pub(crate) fn template_names(dir: &Path) -> Result<Vec<String>> {
    let layout = layout();
    let mut names = vec![
        layout.state.clone(),
        layout.record.clone(),
        layout.execution.clone(),
        layout.verification.clone(),
        layout.criteria.clone(),
    ];
    let lean = state_is_lean(&dir.join(layout.state.to_lowercase()))?;
    names.extend(document_names(lean));
    Ok(names)
}

/// Instrução do `vostok task describe`: o que escrever ao fim da tarefa.
pub(crate) fn guide(harness: &Harness, task: &Path) -> Result<String> {
    if is_lean(task)? {
        let max = task_summary::done_max(harness)?;
        return Ok(format!("Escreva a parte `**{DONE_PART}:**` do `{SUMMARY_FILE}`, com até {max} caracteres, para quem não é técnico: o que a tarefa entregou e por que importa, em linguagem simples, sem caminhos, comandos nem termos do harness. Mantenha a parte `**{PLAN_PART}:**` como está. Descreva o que foi feito, a partir do material abaixo, sem copiar os passos."));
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
pub(crate) fn detail_files(task: &Path) -> Result<Vec<String>> {
    let layout = layout();
    let mut names = vec![
        layout.execution.clone(),
        layout.verification.clone(),
        layout.criteria.clone(),
    ];
    names.extend(document_names(is_lean(task)?));
    Ok(names)
}

/// Problemas dos documentos escritos no detalhamento.
pub(crate) fn detail_errors(harness: &Harness, task: &Path, running: bool) -> Result<Vec<String>> {
    if is_lean(task)? {
        return task_summary::plan_errors(harness, task, running);
    }
    let id = task_id_of(task);
    let mut errors = Vec::new();
    for (_, name) in document_files() {
        if !template_leftovers(&read(&task.join(name))?).is_empty() {
            errors.push(format!(
                "o documento {name} de {id} ainda está no template; escreva-o com o que a tarefa vai fazer"
            ));
        }
    }
    Ok(errors)
}

/// Documentos com o hash guardado no início, para o `finish` exigir que mudem. O resumo não entra:
/// a parte que falta nele já é cobrada.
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
        task_summary::done_errors(harness, task)?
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
    if is_lean(task)? {
        return Ok(format!(
            "- [{SUMMARY_HEADING}]({SUMMARY_FILE}): o que vai mudar e o que ficou pronto."
        ));
    }
    let layout = layout();
    Ok(format!(
        "- [{}]({})\n- [{}]({})",
        layout.executive_heading, layout.executive, layout.technical_heading, layout.technical
    ))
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
    if !is_lean_final(task, files)? {
        return Ok([part(task, &files.executive), part(task, &files.technical)]);
    }
    let decisions = decisions(&part(task, &files.execution));
    Ok([
        task_summary::done_text(&part(task, SUMMARY_FILE)),
        decisions.unwrap_or_else(|| NOT_APPLICABLE.to_string()),
    ])
}

/// Título e texto de cada fonte da finalização; o resumo entra inteiro.
pub(crate) fn source_texts(task: &Path, files: &TaskFiles) -> Result<[(String, String); 2]> {
    if !is_lean_final(task, files)? {
        return Ok([
            (
                files.executive_heading.clone(),
                part(task, &files.executive),
            ),
            (
                files.technical_heading.clone(),
                part(task, &files.technical),
            ),
        ]);
    }
    let summary = without_comments(&part(task, SUMMARY_FILE));
    let decisions = decisions(&part(task, &files.execution));
    Ok([
        (SUMMARY_HEADING.to_string(), summary.trim().to_string()),
        (DECISIONS.to_string(), decisions.unwrap_or_default()),
    ])
}

/// Arquivos cujo texto a finalização leve cobra, na ordem de `final_texts`.
pub(crate) fn final_files(task: &Path, files: &TaskFiles) -> Result<Vec<String>> {
    if is_lean_final(task, files)? {
        return Ok(vec![SUMMARY_FILE.to_string()]);
    }
    Ok(vec![files.executive.clone(), files.technical.clone()])
}

/// Arquivos de texto que a API do painel entrega, sem a extensão.
#[cfg(feature = "painel")]
pub(crate) fn panel_files(task: &Path) -> Vec<&'static str> {
    let documents: &[&str] = if state_is_lean(&task.join("estado.yml")).unwrap_or(false) {
        &["resumo"]
    } else {
        &["executivo", "tecnico"]
    };
    let mut names = vec!["execucao", "verificacao", "criterios"];
    names.extend(documents);
    names.push("registro");
    names
}
