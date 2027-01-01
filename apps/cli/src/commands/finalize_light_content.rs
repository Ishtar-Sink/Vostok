//! content.md da finalização leve, montado dos textos e das evidências das tarefas (RN-04).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::commands::finalize::{
    evidence_heading, log_command, problem_list, Finalization, Task, TaskFiles, EVIDENCE_HOW,
    EVIDENCE_PROOF, EVIDENCE_READ, NOT_APPLICABLE,
};
use crate::commands::finalize_cancelled::{covers_list, requirement_map};
use crate::commands::finalize_light;
use crate::commands::quick::task_ref;
use crate::commands::story::documents;
use crate::commands::task_documents;
use crate::support::{render, template_leftovers};

const BUILT_BY_CLI: &str =
    "Documento montado pela CLI com os textos das tarefas (finalização leve).";
const NO_DECISION: &str = "Nenhuma decisão pendente.";
const CODE_MAP_HEADER: &str = "| Caminho | Papel | Testes |\n|---|---|---|";
const COVERAGE_HEADER: &str = "| ID | O que foi verificado | Evidência |\n|---|---|---|";
const NO_PROOF: &str = "-";

pub(crate) fn create(f: &Finalization, file: &Path) -> Result<()> {
    check_texts(f)?;
    let template = fs::read_to_string(f.content_template()?)
        .context("não foi possível ler o template do conteúdo")?;
    let content = format!(
        "{}\n{}{}",
        finalize_light::marker(f),
        fill(&template, &values(f)?),
        evidence_blocks(f)?
    );
    fs::create_dir_all(f.content_dir()?)?;
    crate::safe_write::write(file, content)?;
    println!(
        "Finalização leve: {} ({} tarefas). content.md montado pela CLI, sem síntese.",
        f.id,
        f.tasks.len()
    );
    // Na spec, a linha é a do `spec next`; a tarefa avulsa não tem `next` de nível.
    if task_ref::is_quick_id(&f.id) {
        println!("Próximo: vostok finalize validate {}", f.id);
    }
    Ok(())
}

fn is_comment(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("<!--") && line.ends_with("-->")
}

fn is_written(text: &str) -> bool {
    template_leftovers(text).is_empty()
        && text
            .lines()
            .any(|line| !line.trim().is_empty() && !is_comment(line))
}

/// Recusa a tarefa sem os textos do formato dela: a CLI só monta o que já foi escrito (CB-04).
pub(crate) fn check_texts(f: &Finalization) -> Result<()> {
    let files = TaskFiles::read(&f.harness.config_file("tasks.yml"));
    let mut problems = Vec::new();
    for task in &f.tasks {
        let id = task.id();
        let ids = task_ref::joined(&f.id, &id, " ");
        let names = task_documents::final_files(&task.path, &files)?;
        for (file, text) in names.iter().zip([&task.executive, &task.technical]) {
            if !is_written(text) {
                problems.push(format!(
                    "{id}: {file} não preenchido em {}; escreva-o a partir de vostok task describe {ids}",
                    f.rel(&task.path.join(file))
                ));
            }
        }
    }
    if !problems.is_empty() {
        bail!(problem_list(
            &format!(
                "{} não pode ter a finalização leve; escreva o texto que falta:",
                finalize_light::subject(&f.id)
            ),
            &problems
        ));
    }
    Ok(())
}

/// Texto da tarefa dentro de uma seção do conteúdo: os títulos descem para `###`, porque `#` e `##`
/// separam as seções, e a linha de código que parece título ganha um recuo.
fn embedded(text: &str) -> String {
    let mut in_code = false;
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code && is_comment(line) {
            continue;
        }
        let title = line.strip_prefix("# ").or_else(|| line.strip_prefix("## "));
        out.push(match title {
            Some(_) if in_code => format!(" {line}"),
            Some(title) => format!("### {title}"),
            None => line.to_string(),
        });
    }
    out.join("\n").trim_matches('\n').to_string()
}

fn plain_title(task: &Task) -> String {
    task.title().trim_end_matches('.').to_string()
}

fn joined_by_task(f: &Finalization, separator: &str, text: impl Fn(&Task) -> String) -> String {
    let texts: Vec<String> = f.tasks.iter().map(text).collect();
    texts.join(separator)
}

fn values(f: &Finalization) -> Result<HashMap<&'static str, String>> {
    let delivered = joined_by_task(f, "\n\n", |task| {
        format!(
            "**{}.**\n\n{}",
            plain_title(task),
            embedded(&task.executive)
        )
    });
    let mut done = joined_by_task(f, "\n\n", |task| {
        format!(
            "### {}: {}\n\n{}",
            task.id(),
            task.title(),
            embedded(&task.technical)
        )
    });
    if let Some(stories) = documents::document_section(&f.harness, &f.id)? {
        done.push_str(&format!("\n\n{stories}"));
    }
    let mut evidences = 0;
    for task in &f.tasks {
        evidences += f.evidence_items(task)?.len();
    }
    Ok(HashMap::from([
        ("SPEC_ID", f.id.clone()),
        (
            "EXEC_RESULT",
            format!("{}.", joined_by_task(f, "; ", plain_title)),
        ),
        ("EXEC_DECISION", NO_DECISION.to_string()),
        ("EXEC_SUMMARY", BUILT_BY_CLI.to_string()),
        ("EXEC_DELIVERED", delivered),
        ("TECH_SUMMARY", BUILT_BY_CLI.to_string()),
        ("TECH_DONE", done),
        ("TECH_CODE_MAP", code_map(f)?),
        ("TECH_REFERENCES", format!("- {}", f.id)),
        (
            "EVIDENCE_SUMMARY",
            format!("{evidences} evidência(s) de {} tarefa(s).", f.tasks.len()),
        ),
        ("EVIDENCE_COVERAGE", coverage(f)?),
    ]))
}

fn table(header: &str, rows: &[String]) -> String {
    if rows.is_empty() {
        return NOT_APPLICABLE.to_string();
    }
    format!("{header}\n{}", rows.join("\n"))
}

fn code_map(f: &Finalization) -> Result<String> {
    let rows: Vec<String> = f
        .changed_items()?
        .into_iter()
        .map(|(action, path)| format!("| `{path}` | {action} | - |"))
        .collect();
    Ok(table(CODE_MAP_HEADER, &rows))
}

/// IDs `RF-<número>` citados num texto, sem repetição.
fn cited_requirements(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (start, prefix) in text.match_indices("RF-") {
        let digits: String = text[start + prefix.len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let id = format!("{prefix}{digits}");
        if !digits.is_empty() && !found.contains(&id) {
            found.push(id);
        }
    }
    found
}

/// Primeira evidência de cada tarefa, sem repetição, ou `-`.
fn proofs<'a>(
    tasks: impl Iterator<Item = &'a String>,
    evidence: &HashMap<String, String>,
) -> String {
    let mut found: Vec<&str> = Vec::new();
    for proof in tasks.filter_map(|task| evidence.get(task)) {
        if !found.contains(&proof.as_str()) {
            found.push(proof);
        }
    }
    if found.is_empty() {
        NO_PROOF.to_string()
    } else {
        found.join(", ")
    }
}

/// Linha de um critério de aceite: atendido só quando todos os requisitos que ele cita foram entregues.
fn criterion_row(
    line: &str,
    map: &[(String, Vec<String>)],
    evidence: &HashMap<String, String>,
) -> Option<String> {
    let text = line
        .strip_prefix("- [ ] ")
        .or_else(|| line.strip_prefix("- [x] "))?;
    let digits: String = text
        .strip_prefix("CA-")?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let cited = cited_requirements(text);
    let delivered: Option<Vec<&Vec<String>>> = cited
        .iter()
        .map(|id| map.iter().find(|(found, _)| found == id).map(|(_, t)| t))
        .collect();
    let row = match delivered.filter(|tasks| !tasks.is_empty()) {
        Some(tasks) => format!(
            "atendido: requisitos entregues pelas tarefas concluídas | {}",
            proofs(tasks.into_iter().flatten(), evidence)
        ),
        None => format!("parcial: sem conferência na finalização leve | {NO_PROOF}"),
    };
    Some(format!("| CA-{digits} | {row} |"))
}

fn coverage(f: &Finalization) -> Result<String> {
    let mut pairs = Vec::new();
    let mut evidence = HashMap::new();
    for task in &f.tasks {
        let id = task.id();
        pairs.push((id.clone(), task.field("covers").unwrap_or_default()));
        if let Some((name, _)) = f.evidence_items(task)?.first() {
            evidence.insert(id.clone(), format!("{id} / {name}"));
        }
    }
    let map = requirement_map(&pairs);
    let mut rows: Vec<String> = map
        .iter()
        .map(|(id, tasks)| {
            format!(
                "| {id} | entregue pela {} | {} |",
                tasks.join(", "),
                proofs(tasks.iter(), &evidence)
            )
        })
        .collect();
    let spec = fs::read_to_string(&f.spec).unwrap_or_default();
    rows.extend(
        spec.lines()
            .filter_map(|line| criterion_row(line, &map, &evidence)),
    );
    Ok(table(COVERAGE_HEADER, &rows))
}

/// Nome da variável quando a linha é só ela: `#{NOME}`.
fn lone_variable(line: &str) -> Option<&str> {
    line.strip_prefix("#{")?
        .strip_suffix('}')
        .filter(|name| !name.contains(['{', '}']))
}

/// Preenche o template linha a linha; a seção sem valor vira "Não se aplica.".
fn fill(template: &str, values: &HashMap<&'static str, String>) -> String {
    let mut out = String::new();
    for line in template.lines() {
        match lone_variable(line) {
            Some(name) => out.push_str(values.get(name).map_or(NOT_APPLICABLE, String::as_str)),
            None => out.push_str(&render(line, values)),
        }
        out.push('\n');
    }
    out
}

fn evidence_blocks(f: &Finalization) -> Result<String> {
    let mut out = String::new();
    for task in &f.tasks {
        let id = task.id();
        let covers = covers_list(&task.field("covers").unwrap_or_default()).join(", ");
        let covers = if covers.is_empty() {
            NOT_APPLICABLE.to_string()
        } else {
            covers
        };
        let dir = f.task_evidence_dir(task)?;
        for (index, (name, _)) in f.evidence_items(task)?.into_iter().enumerate() {
            let how = log_command(&dir.join(&name)).map_or_else(
                || NOT_APPLICABLE.to_string(),
                |command| format!("`{command}`"),
            );
            out.push_str(&format!(
                "\n{}\n\n- **{EVIDENCE_PROOF}:** cobre {covers} ({id}).\n- **{EVIDENCE_HOW}:** {how}\n- **{EVIDENCE_READ}:** {NOT_APPLICABLE}\n",
                evidence_heading(&id, index, &name)
            ));
        }
    }
    Ok(out)
}
