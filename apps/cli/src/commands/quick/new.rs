//! vostok task new: numera e grava a pasta da tarefa avulsa (SPEC-108, RF-01, RF-02).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::commands::quick::{document, task_ref};
use crate::commands::task::{init_layout, layout, task_template_dir, write, TaskDoc};
use crate::harness::Harness;
use crate::support::{clean_title, config_get, config_list, config_set, render, yaml_escape};

const SEQUENCE_KEY: &str = "quick_tasks";
const DEFAULT_DIGITS: usize = 3;
const QUICK_PERSONA: &str = "desenvolvedor";
const QUICK_PROFILE: &str = "padrao";
const DEFAULT_TYPE: &str = "tarefa";

fn clean_request(request: &str) -> Result<String> {
    let request = request.trim();
    if request.is_empty() {
        bail!("o pedido não pode ser vazio; passe --request \"<o que foi pedido>\"");
    }
    if request.contains("#{") {
        bail!("o pedido não pode conter '#{{', reservado para variáveis de template");
    }
    if request
        .lines()
        .any(|line| line.trim_end() == document::DONE_WHEN)
    {
        bail!(
            "o pedido não pode ter a linha '{}', que separa o pedido do critério de pronto",
            document::DONE_WHEN
        );
    }
    Ok(request.to_string())
}

/// Nome do arquivo da tarefa e texto do template de cada um, menos o README.
fn read_templates(harness: &Harness) -> Result<Vec<(String, String)>> {
    let quick = document::template_path(harness)?;
    if !quick.is_file() {
        bail!(
            "template não encontrado: {}; rode: vostok update",
            quick.display()
        );
    }
    let dir = harness
        .path("templates")?
        .join(task_template_dir(&harness.config_file("tasks.yml")));
    let layout = layout();
    [
        &layout.state,
        &layout.record,
        &layout.execution,
        &layout.verification,
        &layout.criteria,
        &layout.executive,
        &layout.technical,
    ]
    .into_iter()
    .map(|name| {
        let path = dir.join(name.to_lowercase());
        let text = fs::read_to_string(&path).with_context(|| {
            format!(
                "template não encontrado: {}; rode: vostok update",
                path.display()
            )
        })?;
        Ok((name.clone(), text))
    })
    .collect()
}

fn quick_numbers(dir: &Path) -> Vec<u64> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| task_ref::is_quick_id(name))
        .filter_map(|name| name.rsplit_once('-')?.1.parse().ok())
        .collect()
}

/// Maior número entre as avulsas ativas e as arquivadas.
fn existing_greatest(harness: &Harness) -> Result<u64> {
    let mut numbers = quick_numbers(&harness.path("tasks")?);
    numbers.extend(quick_numbers(&harness.path("archive")?));
    Ok(numbers.into_iter().max().unwrap_or(0))
}

/// Número seguinte ao maior já usado. Sem a chave (harness antigo), vale o das pastas.
fn next_number(harness: &Harness) -> Result<u64> {
    let path = harness.config_file("sequences.yml");
    let stored = match config_get(&path, SEQUENCE_KEY) {
        Ok(value) => value
            .parse::<u64>()
            .with_context(|| format!("{SEQUENCE_KEY} inválido em {}: '{value}'", path.display()))?,
        Err(_) => 0,
    };
    Ok(stored.max(existing_greatest(harness)?) + 1)
}

fn record_number(harness: &Harness, number: u64) -> Result<()> {
    let path = harness.config_file("sequences.yml");
    if config_get(&path, SEQUENCE_KEY).is_ok() {
        return config_set(&path, SEQUENCE_KEY, &number.to_string());
    }
    let mut text = if path.is_file() {
        fs::read_to_string(&path)
            .with_context(|| format!("não foi possível ler {}", path.display()))?
    } else {
        String::new()
    };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    write(&path, &format!("{text}{SEQUENCE_KEY}: {number}\n"))
}

fn state_text(template: &str, values: &HashMap<&str, String>) -> String {
    let mut text = String::new();
    for line in render(template, values).lines() {
        if line.starts_with("spec:") || line.starts_with("wave:") {
            continue;
        }
        text.push_str(line);
        text.push('\n');
        if line.starts_with("id:") {
            text.push_str("kind: quick\n");
        }
    }
    text
}

fn template_values(harness: &Harness, id: &str, title: &str) -> HashMap<&'static str, String> {
    let config = harness.config_file("tasks.yml");
    let task_type = config_list(&config, "task_types")
        .ok()
        .and_then(|types| types.into_iter().next())
        .unwrap_or_else(|| DEFAULT_TYPE.to_string());
    let status = config_get(&config, "status.pending").unwrap_or_else(|_| "pending".to_string());
    HashMap::from([
        ("TASK_ID", id.to_string()),
        ("SPEC_ID", id.to_string()),
        ("TASK_TITLE", title.to_string()),
        ("TASK_TITLE_YAML", yaml_escape(title)),
        ("TASK_DESCRIPTION_YAML", yaml_escape(title)),
        ("TASK_PROFILE", QUICK_PROFILE.to_string()),
        ("TASK_HIGH_RISK", "não".to_string()),
        ("TASK_PERSONA", QUICK_PERSONA.to_string()),
        ("TASK_TYPE", task_type),
        ("TASK_STATUS", status),
        ("TASK_DEPENDS", String::new()),
        ("TASK_CLOSES_AFTER", String::new()),
        ("TASK_COVERS", String::new()),
    ])
}

fn quick_id(harness: &Harness, number: u64) -> String {
    let digits = config_get(&harness.config_file("tasks.yml"), "quick_id.digits")
        .ok()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(DEFAULT_DIGITS);
    format!("{}-{number:0digits$}", task_ref::quick_prefix())
}

fn write_folder(
    folder: &Path,
    templates: &[(String, String)],
    values: &HashMap<&str, String>,
    request: &str,
) -> Result<()> {
    fs::create_dir(folder)
        .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    for (name, template) in templates {
        let text = if *name == layout().state {
            state_text(template, values)
        } else {
            render(template, values)
        };
        write(&folder.join(name), &text)?;
    }
    write(&folder.join(&layout().readme), &document::seed(request))
}

pub(crate) fn run(title: &str, request: &str) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let title = clean_title(title)?;
    let request = clean_request(request)?;
    init_layout(&harness);
    let templates = read_templates(&harness)?;
    let number = next_number(&harness)?;
    let id = quick_id(&harness, number);

    let tasks = harness.path("tasks")?;
    fs::create_dir_all(&tasks)
        .with_context(|| format!("não foi possível criar {}", tasks.display()))?;
    let folder = tasks.join(&id);
    let values = template_values(&harness, &id, &title);
    write_folder(&folder, &templates, &values, &request)?;

    let hash_field = config_get(&harness.config_file("specs.yml"), "content_hash_field")
        .unwrap_or_else(|_| "content_hash".to_string());
    TaskDoc::at(&folder).store_hashes(&hash_field)?;
    record_number(&harness, number)?;

    println!("Tarefa avulsa {id} criada em {}", folder.display());
    crate::commands::cycle::announce(&format!(
        "escreva \"Pronto quando\" no README.md de {id}, detalhe os arquivos da tarefa e rode vostok task detail validate {id}"
    ));
    Ok(())
}
