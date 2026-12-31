//! Detalhamento das tarefas por dependências (SPEC-109).

pub(crate) mod autonomy;
mod brief;
pub(crate) mod lean;
mod quick_brief;
mod record;

pub(crate) use brief::{covered_rows, spec_text};
pub(crate) use record::record_one;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::task::{is_task_folder, status_of, task_entries, task_id_of, TaskDoc, Tasks};
use super::task_cancel::{cancelled_status, is_closed};
use super::task_documents;
use crate::commands::quick::{detailing, task_ref};
use crate::commands::story::turn::Turn;
use crate::harness::Harness;
use crate::models::PROFILES;
use crate::support::{config_get, config_list, template_leftovers};

const DETAIL_BY_DEPENDENCY: &str = "detail_by_dependency";
const DETAIL_SINGLE_PASS: &str = "detail_single_pass";
const DETAIL_MODEL_BY_PROFILE: &str = "detail_model_by_profile";
const FULL_PERSONAS: &str = "arquiteto, engenheiro, qa-lead";
const CONTEXT_COMMAND: &str = "vostok context load --skill approve-plan --persona arquiteto --persona engenheiro --persona qa-lead";

/// Subcomandos de `vostok task detail`.
#[derive(Debug, clap::Subcommand)]
pub enum DetailCommand {
    /// Lista as tarefas prontas para detalhar e as que esperam dependências.
    Ready { spec_id: String },
    /// Indica as personas, o perfil, o modelo e o contexto do detalhamento da tarefa.
    Brief {
        spec_id: String,
        task_id: String,
        /// Parte da saída a imprimir, quando ela passa do teto.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        parte: Option<u32>,
    },
    /// Valida as tarefas detalhadas, como o vostok plan approve validate.
    Validate {
        spec_id: String,
        #[arg(required = true)]
        task_ids: Vec<String>,
    },
    /// Registra o detalhamento: hash e linha no registro, sem ajuste.
    Record {
        spec_id: String,
        #[arg(required = true)]
        task_ids: Vec<String>,
        /// Detalhamento a pedido do usuário com dependência fora de done.
        #[arg(long)]
        antecipado: bool,
    },
}

pub(crate) fn run(tasks: &Tasks, command: DetailCommand) -> Result<()> {
    let report = match command {
        DetailCommand::Ready { spec_id } => ready_report(tasks, &spec_id)?,
        DetailCommand::Brief {
            spec_id,
            task_id,
            parte,
        } if task_ref::is_quick_id(&spec_id) => {
            return quick_brief::run(tasks, &spec_id, &task_id, parte)
        }
        DetailCommand::Brief {
            spec_id,
            task_id,
            parte,
        } => return brief::run(tasks, &spec_id, &task_id, parte),
        DetailCommand::Validate { spec_id, task_ids } if task_ref::is_quick_id(&spec_id) => {
            return detailing::validate(tasks, &spec_id, &task_ids)
        }
        DetailCommand::Validate { spec_id, task_ids } => {
            return record::validate(tasks, &spec_id, &task_ids)
        }
        DetailCommand::Record {
            spec_id,
            task_ids,
            antecipado,
        } if task_ref::is_quick_id(&spec_id) => {
            return detailing::record(tasks, &spec_id, &task_ids, antecipado)
        }
        DetailCommand::Record {
            spec_id,
            task_ids,
            antecipado,
        } => return record::record(tasks, &spec_id, &task_ids, antecipado),
    };
    print!("{report}");
    Ok(())
}

/// Lista de IDs de um campo do estado (`chave: [TASK-01, TASK-02]`).
pub(crate) fn id_list(file: &Path, key: &str) -> Vec<String> {
    TaskDoc::at(file)
        .get(key)
        .unwrap_or_default()
        .replace(['[', ']'], "")
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// Dependências do front-matter (`depends_on: [TASK-01, TASK-02]`).
pub(crate) fn dependencies_of(file: &Path) -> Vec<String> {
    id_list(file, "depends_on")
}

fn joined(dependencies: &[(String, String)]) -> String {
    dependencies
        .iter()
        .map(|(id, status)| format!("{id} ({status})"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ready_report(tasks: &Tasks, spec: &str) -> Result<String> {
    let dir = tasks.tasks_root.join(spec);
    if !dir.is_dir() {
        bail!("a spec {spec} não tem tarefas");
    }
    let harness = &tasks.harness;
    let by_dependency = detail_by_dependency(harness);
    let turn = Turn::load(harness, spec)?;
    let (mut ready, mut waiting, mut outside) = (Vec::new(), Vec::new(), Vec::new());
    for file in task_entries(&dir)? {
        if !is_to_detail(&file, &tasks.status.pending) {
            continue;
        }
        let id = task_id_of(&file);
        if let Some(reason) = turn.outside(&id) {
            outside.push(format!("- {id}: {reason}"));
            continue;
        }
        let open = open_dependencies(&dir, &file, harness);
        if !by_dependency || open.is_empty() {
            ready.push(ready_line(harness, &dir, &file));
        } else {
            waiting.push(format!("- {id}: {}", joined(&open)));
        }
    }
    let mut lines = if ready.is_empty() {
        vec!["Nenhuma tarefa pronta para detalhar.".to_string()]
    } else {
        [vec![format!("Prontas para detalhar em {spec}:")], ready].concat()
    };
    if !waiting.is_empty() {
        lines.push("A detalhar, esperando dependências:".to_string());
        lines.extend(waiting);
    }
    if !outside.is_empty() {
        lines.push("A detalhar, fora da história da vez:".to_string());
        lines.extend(outside);
    }
    Ok(lines.join("\n") + "\n")
}

fn ready_line(harness: &Harness, dir: &Path, file: &Path) -> String {
    let profile = crate::models::task_profile(harness, file);
    let depends = dependencies_with_status(dir, file);
    let reason = if depends.is_empty() {
        "sem dependências".to_string()
    } else {
        format!("depende de {}", joined(&depends))
    };
    format!("- {} ({profile}): {reason}", task_id_of(file))
}

/// Pasta da tarefa, ou o arquivo único `{id}.md` quando não há pasta.
fn task_path(dir: &Path, id: &str) -> PathBuf {
    let folder = dir.join(id);
    if folder.exists() {
        folder
    } else {
        dir.join(format!("{id}.md"))
    }
}

fn dependencies_with_status(dir: &Path, file: &Path) -> Vec<(String, String)> {
    dependencies_of(file)
        .into_iter()
        .map(|id| {
            let status = status_of(&task_path(dir, &id));
            (id, status)
        })
        .collect()
}

/// Perfis detalhados por um só subagente; `[a, b]` na linha ou lista em bloco.
fn single_pass_profiles(harness: &Harness) -> Result<Vec<String>> {
    let config = harness.config_file("tasks.yml");
    let value = match config_get(&config, DETAIL_SINGLE_PASS) {
        Ok(value) => value,
        Err(_) => return Ok(Vec::new()),
    };
    let items: Vec<String> = if value.is_empty() {
        config_list(&config, DETAIL_SINGLE_PASS)?
    } else {
        value
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect()
    };
    if let Some(item) = items.iter().find(|item| !PROFILES.contains(&item.as_str())) {
        bail!(
            "{DETAIL_SINGLE_PASS} tem o perfil '{item}' fora de profile_levels; use {}",
            PROFILES.join(", ")
        );
    }
    Ok(items)
}

/// Texto de `Personas:` e de `Modelo do detalhamento:` do perfil, usado no brief e no registro.
pub(super) fn personas_and_model(tasks: &Tasks, profile: &str) -> Result<(String, String)> {
    let harness = &tasks.harness;
    let profile = profile.to_string();
    let personas = if single_pass_profiles(harness)?.contains(&profile) {
        "engenheiro (passada única)"
    } else {
        FULL_PERSONAS
    };
    let by_profile = config_get(&harness.config_file("tasks.yml"), DETAIL_MODEL_BY_PROFILE)
        .map(|value| value == "true")
        .unwrap_or(false);
    let model = if by_profile {
        let alias = crate::models::for_profile(harness, &profile)?.model;
        format!("perfil {profile} ({alias})")
    } else {
        "o mais capaz".to_string()
    };
    Ok((personas.to_string(), model))
}

/// Variáveis `#{NOME}` da linha, na ordem, sem as precedidas de crase (a regra de `has_leftover`).
pub(crate) fn placeholder_variables(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(offset) = line[index..].find("#{") {
        let start = index + offset;
        let name: String = line[start + 2..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        let closes = line[start + 2 + name.len()..].starts_with('}');
        if !name.is_empty() && closes && (start == 0 || bytes[start - 1] != b'`') {
            found.push(format!("#{{{name}}}"));
        }
        index = start + 2;
    }
    found
}

/// Verdadeiro quando toda linha não vazia do texto é exatamente uma variável `#{TASK_...}`.
pub(crate) fn is_placeholder_body(text: &str) -> bool {
    let mut any = false;
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let variables = placeholder_variables(line);
        if variables.len() != 1 || variables[0] != line || !line.starts_with("#{TASK_") {
            return false;
        }
        any = true;
    }
    any
}

/// Chave ausente vale falso: o projeto ainda não rodou o `vostok update` desta versão.
pub(crate) fn detail_by_dependency(harness: &Harness) -> bool {
    config_get(&harness.config_file("tasks.yml"), DETAIL_BY_DEPENDENCY)
        .map(|value| value == "true")
        .unwrap_or(false)
}

/// Texto que o detalhamento preenche: os arquivos de execução e de descrição, sem o estado.
fn detail_text(file: &Path) -> String {
    if !is_task_folder(file) {
        return fs::read_to_string(file).unwrap_or_default();
    }
    task_documents::detail_files()
        .iter()
        .map(|name| fs::read_to_string(file.join(name)).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Tarefa pendente que ainda tem variáveis do template sem preencher.
pub(crate) fn is_to_detail(file: &Path, pending: &str) -> bool {
    status_of(file) == pending && !template_leftovers(&detail_text(file)).is_empty()
}

/// Dependências da tarefa ainda não fechadas, com o status de cada uma.
pub(crate) fn open_dependencies(
    dir: &Path,
    file: &Path,
    harness: &Harness,
) -> Vec<(String, String)> {
    let config = harness.config_file("tasks.yml");
    let done = config_get(&config, "status.done").unwrap_or_default();
    let cancelled = cancelled_status(harness);
    dependencies_of(file)
        .into_iter()
        .filter_map(|id| {
            let status = status_of(&task_path(dir, &id));
            (!is_closed(&status, &done, &cancelled)).then_some((id, status))
        })
        .collect()
}

/// Tarefas a detalhar que esperam dependências abertas ou a vez da história: ficam fora da aprovação
/// do plano.
pub(crate) fn waiting_detail(harness: &Harness, dir: &Path) -> Result<HashSet<String>> {
    if !dir.is_dir() {
        return Ok(HashSet::new());
    }
    let by_dependency = detail_by_dependency(harness);
    let turn = Turn::load(harness, &task_id_of(dir))?;
    let pending = config_get(&harness.config_file("tasks.yml"), "status.pending")?;
    Ok(task_entries(dir)?
        .into_iter()
        .filter(|file| {
            let waits = || by_dependency && !open_dependencies(dir, file, harness).is_empty();
            is_to_detail(file, &pending) && (!turn.takes(&task_id_of(file)) || waits())
        })
        .map(|file| task_id_of(&file))
        .collect())
}
