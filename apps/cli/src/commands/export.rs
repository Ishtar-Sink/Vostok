//! `vostok export`: o projeto, a spec ou a tarefa avulsa em JSON, com todos os níveis abaixo (SPEC-136, RF-08).
//! Só lê, e o JSON só é impresso depois de montado por inteiro.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use clap::Args;
use serde_json::{json, Map, Value};

use crate::commands::plan::waves;
use crate::commands::project;
use crate::commands::quick::task_ref::{is_quick_id, is_spec_id};
use crate::commands::spec::{find_by_id, Specs};
use crate::commands::story::state::Board;
use crate::commands::subtask::{out, status::TaskStage, store};
use crate::commands::task::{task_entries, task_id_of, TaskDoc, Tasks};
use crate::commands::task_delivery::DELIVERY_FILE;
use crate::commands::task_detail::id_list;
use crate::harness::Harness;
use crate::support::{frontmatter_lines, markdown_section};

const FORMAT: u32 = 1;
const OBJECTIVE_SECTION: &str = "Objetivo";
const ARCHIVED_SPEC: &str = "spec.md";
const ARCHIVED_TASKS: &str = "tasks";

#[derive(Debug, Args)]
pub struct ExportArgs {
    /// ID do projeto, da spec ou da tarefa avulsa.
    #[arg(value_name = "PRJ_ID|SPEC_ID|QT_ID")]
    id: String,
}

pub fn run(args: ExportArgs) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let value = root(&tasks, &args.id)?;
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}

/// A raiz segue o ID pedido.
fn root(tasks: &Tasks, id: &str) -> Result<Value> {
    if project::is_project_id(id) {
        return Ok(with_header("projeto", project_object(tasks, id)?));
    }
    if is_quick_id(id) {
        return Ok(with_header("avulsa", quick_task(tasks, id)?));
    }
    if is_spec_id(id) {
        return Ok(with_header("spec", spec_object(tasks, id)?));
    }
    bail!("ID inválido: '{id}'; use PRJ-NNN, SPEC-NNN ou QT-NNN")
}

fn with_header(kind: &str, fields: Map<String, Value>) -> Value {
    let mut root = Map::new();
    root.insert("formato".to_string(), json!(FORMAT));
    root.insert("tipo".to_string(), json!(kind));
    root.extend(fields);
    Value::Object(root)
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn project_object(tasks: &Tasks, id: &str) -> Result<Map<String, Value>> {
    let dir = project_folder(tasks, id)?;
    let state_path = dir.join(project::STATE_FILE);
    let state = fs::read_to_string(&state_path)
        .with_context(|| format!("não foi possível ler {}", state_path.display()))?;
    let field = |key: &str| {
        let lines: Vec<&str> = state.lines().collect();
        front_field(&lines, key).ok_or_else(|| anyhow!("falta '{key}' em {}", state_path.display()))
    };
    let specs = project::children(&tasks.harness, id)?
        .iter()
        .map(|child| spec_object(tasks, &child.id).map(Value::Object))
        .collect::<Result<Vec<_>>>()?;
    Ok(object(json!({
        "id": id,
        "titulo": field("title")?,
        "descricao": brief_objective(&dir)?,
        "estado": field("status")?,
        "specs": specs,
    })))
}

/// A pasta ativa do projeto ou a do arquivo.
fn project_folder(tasks: &Tasks, id: &str) -> Result<PathBuf> {
    let active = project::project_dir(&tasks.harness, id);
    if active.join(project::STATE_FILE).is_file() {
        return Ok(active);
    }
    let archived = tasks.harness.path("archive")?.join(id);
    if archived.join(project::STATE_FILE).is_file() {
        return Ok(archived);
    }
    bail!("projeto {id} não encontrado")
}

fn brief_objective(dir: &Path) -> Result<String> {
    let path = dir.join(project::BRIEF_FILE);
    if !path.is_file() {
        return Ok(String::new());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    Ok(objective(&content))
}

/// Valor de uma chave no começo da linha, como no front-matter.
fn front_field(lines: &[&str], key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    let found = lines.iter().find_map(|line| line.strip_prefix(&prefix));
    found.map(project::scalar)
}

fn spec_object(tasks: &Tasks, id: &str) -> Result<Map<String, Value>> {
    let path = spec_file(tasks, id)?;
    let content = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let lines = frontmatter_lines(&content)
        .ok_or_else(|| anyhow!("{} não tem front-matter", path.display()))?;
    let field = |key: &str| front_field(&lines, key).unwrap_or_default();
    let (stories, list) = match tasks_dir(tasks, id)? {
        Some(dir) => (stories(tasks, id, &dir)?, task_list(tasks, &dir)?),
        None => (Vec::new(), Vec::new()),
    };
    Ok(object(json!({
        "id": id,
        "titulo": field("title"),
        "descricao": objective(&content),
        "estado": field("status"),
        "projeto": project::spec_parent(&content),
        "historias": stories,
        "tarefas": list,
    })))
}

/// O arquivo que vale da spec: a refinada, a arquivada ou o rascunho, nesta ordem.
fn spec_file(tasks: &Tasks, id: &str) -> Result<PathBuf> {
    let specs = Specs {
        harness: Harness {
            root: tasks.harness.root.clone(),
        },
    };
    if let Some(path) = find_by_id(&specs.refined_dir()?, id) {
        return Ok(path);
    }
    let archived = tasks.harness.path("archive")?.join(id).join(ARCHIVED_SPEC);
    if archived.is_file() {
        return Ok(archived);
    }
    find_by_id(&specs.draft_dir()?, id).ok_or_else(|| anyhow!("spec {id} não encontrada"))
}

/// A pasta ativa das tarefas ou a do arquivo; `None` na spec que ainda não tem tarefas.
fn tasks_dir(tasks: &Tasks, id: &str) -> Result<Option<PathBuf>> {
    let active = tasks.tasks_root.join(id);
    if active.is_dir() {
        return Ok(Some(active));
    }
    let archived = tasks.harness.path("archive")?.join(id).join(ARCHIVED_TASKS);
    Ok(archived.is_dir().then_some(archived))
}

/// Primeiro parágrafo do Objetivo, numa linha só.
fn objective(content: &str) -> String {
    let section = markdown_section(content, OBJECTIVE_SECTION).unwrap_or_default();
    let paragraph: Vec<&str> = section
        .lines()
        .map(str::trim)
        .skip_while(|line| line.is_empty())
        .take_while(|line| !line.is_empty())
        .collect();
    paragraph.join(" ")
}

fn stories(tasks: &Tasks, id: &str, dir: &Path) -> Result<Vec<Value>> {
    let board = Board::of_dir(tasks, id, dir)?;
    let stories = board.stories.iter().map(|story| {
        let members: Vec<&str> = story.members.iter().map(|task| task.id.as_str()).collect();
        json!({
            "id": story.record.id,
            "titulo": story.record.title,
            "valor": story.record.value,
            "estado": story.state.as_str(),
            "tarefas": members,
        })
    });
    Ok(stories.collect())
}

fn task_list(tasks: &Tasks, dir: &Path) -> Result<Vec<Value>> {
    let entries = task_entries(dir)?;
    let depends: Vec<(String, Vec<String>)> = entries
        .iter()
        .map(|file| (task_id_of(file), id_list(file, "depends_on")))
        .collect();
    let computed = waves(&depends);
    entries
        .iter()
        .map(|file| {
            let recorded = optional(file, "wave").and_then(|wave| wave.parse().ok());
            let wave = recorded.or_else(|| computed.get(&task_id_of(file)).copied());
            task_object(tasks, file, wave).map(Value::Object)
        })
        .collect()
}

fn quick_task(tasks: &Tasks, id: &str) -> Result<Map<String, Value>> {
    let active = tasks.tasks_root.join(id);
    let folder = if active.is_dir() {
        active
    } else {
        let archive = tasks.harness.path("archive")?;
        archive.join(id).join(ARCHIVED_TASKS).join(id)
    };
    if !folder.is_dir() {
        bail!("tarefa {id} não encontrada");
    }
    task_object(tasks, &folder, None)
}

/// O erro diz de qual tarefa é.
fn task_object(tasks: &Tasks, file: &Path, wave: Option<usize>) -> Result<Map<String, Value>> {
    task_fields(tasks, file, wave).map_err(|error| anyhow!("{}: {error:#}", file.display()))
}

fn task_fields(tasks: &Tasks, file: &Path, wave: Option<usize>) -> Result<Map<String, Value>> {
    let status = TaskDoc::at(file).get("status")?;
    let items = store::load(file)?;
    let stage = TaskStage::read(tasks, file);
    let subtasks: Vec<Value> = (0..items.len())
        .map(|index| out::item_json(&items, index, stage))
        .collect();
    Ok(object(json!({
        "id": task_id_of(file),
        "titulo": optional(file, "title").unwrap_or_default(),
        "descricao": optional(file, "description").unwrap_or_default(),
        "estado": status,
        "historia": optional(file, "story"),
        "onda": wave,
        "depende_de": id_list(file, "depends_on"),
        "entrega": delivery(file)?,
        "subtarefas": subtasks,
    })))
}

/// Campo do estado preenchido: ausente, `null` e `-` são a mesma falta.
fn optional(file: &Path, key: &str) -> Option<String> {
    let value = TaskDoc::at(file).get(key).ok()?;
    (!matches!(value.as_str(), "" | "null" | "-")).then_some(value)
}

fn delivery(file: &Path) -> Result<Option<String>> {
    let path = file.join(DELIVERY_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    Ok(Some(text))
}
