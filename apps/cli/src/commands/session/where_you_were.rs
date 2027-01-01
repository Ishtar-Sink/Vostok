//! Seção "Onde você estava" do início da sessão (SPEC-112).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::commands::autonomy::level::{self, Standing, Step};
use crate::commands::autonomy::record::{Record, Target};
use crate::commands::autonomy::{context_block, level_story, scope, store};
use crate::commands::loops::{self, Scope};
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::subtask::{out, status::TaskStage, store as subtask_store};
use crate::commands::{decision, task};
use crate::harness::Harness;
use crate::support::{config_get, markdown_table_rows};

const SOURCES: [&str; 3] = ["startup", "clear", "compact"];

/// Status de tarefa listados, na ordem em que aparecem; `approved` só entra nos itens sob aval.
const STATUSES: [&str; 5] = [
    "in_progress",
    "queued",
    "awaiting_review",
    "executed",
    "approved",
];

/// Posição de `in_progress` em `STATUSES`.
const IN_PROGRESS: usize = 0;

/// Quantos dos primeiros `STATUSES` bastam para um item sem aval aparecer.
const WORKING_COUNT: usize = 4;

const HEADING: &str = "## Onde você estava\n\n";
const DECISIONS_SHOWN: usize = 5;
const LOOPS_SHOWN: usize = 5;
const DECISION_CHARS: usize = 160;

/// Uma tarefa em disco: o ID e a posição do status em `STATUSES`.
struct Task {
    id: String,
    status: usize,
    /// Resumo das subtarefas, só na tarefa em execução que as tem.
    subtasks: Option<String>,
}

type TasksByFolder = BTreeMap<String, Vec<Task>>;

pub fn shows_on(source: &str) -> bool {
    SOURCES.contains(&source)
}

/// O texto da seção em até `budget` caracteres; `None` sem trabalho em andamento.
pub fn section(harness: &Harness, budget: usize) -> Option<String> {
    let avals = active_avals(harness);
    let tasks = tasks_by_folder(harness);
    let mut blocks = aval_blocks(harness, &avals, &tasks);
    blocks.extend(open_blocks(harness, &avals, &tasks));
    (!blocks.is_empty()).then(|| fit(&blocks, budget))
}

fn active_avals(harness: &Harness) -> Vec<(String, Target)> {
    context_block::active_ids(harness)
        .into_iter()
        .filter_map(|id| {
            let target = scope::resolve(harness, &id).ok()?;
            let standing = scope::effective_standing(harness, &target).ok()?;
            (standing == Standing::Active).then_some((id, target))
        })
        .collect()
}

fn status_names(harness: &Harness) -> Vec<String> {
    let config = harness.config_file("tasks.yml");
    STATUSES
        .iter()
        .map(|status| {
            config_get(&config, &format!("status.{status}"))
                .unwrap_or_else(|_| (*status).to_string())
        })
        .collect()
}

fn tasks_by_folder(harness: &Harness) -> TasksByFolder {
    let mut result = TasksByFolder::new();
    let Ok(read) = harness
        .path("tasks")
        .map_err(drop)
        .and_then(|root| fs::read_dir(root).map_err(drop))
    else {
        return result;
    };
    let names = status_names(harness);
    for folder in read.flatten().map(|entry| entry.path()) {
        let name = file_name(&folder);
        if name.starts_with('.') || !folder.is_dir() {
            continue;
        }
        let found = tasks_in(&folder, &name, &names);
        if !found.is_empty() {
            result.insert(name, found);
        }
    }
    result
}

fn tasks_in(folder: &Path, name: &str, names: &[String]) -> Vec<Task> {
    let entries: Vec<PathBuf> = match is_quick_id(name) {
        true => vec![folder.to_path_buf()],
        false => task::task_entries(folder).unwrap_or_default(),
    };
    entries
        .iter()
        .filter_map(|entry| {
            let status = task::TaskDoc::at(entry).get("status").ok()?;
            let index = names.iter().position(|known| *known == status)?;
            let id = file_name(entry).trim_end_matches(".md").to_string();
            let subtasks = (index == IN_PROGRESS)
                .then(|| subtasks_text(entry, &id))
                .flatten();
            Some(Task {
                id,
                status: index,
                subtasks,
            })
        })
        .collect()
}

/// Lista ou estado ilegível fica sem resumo: o início da sessão não falha por causa de um arquivo.
fn subtasks_text(entry: &Path, id: &str) -> Option<String> {
    out::session_text(&subtask_store::load(entry).ok()?, id, TaskStage::Running)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// IDs das tarefas da pasta com aval próprio ou da história delas, e por isso com item próprio.
fn own_aval_tasks(harness: &Harness, avals: &[(String, Target)], folder: &str) -> BTreeSet<String> {
    avals
        .iter()
        .flat_map(|(_, target)| match target {
            Target::Task { spec, task } if spec == folder => vec![task.clone()],
            Target::Story { spec, story } if spec == folder => {
                level_story::members(harness, spec, story).unwrap_or_default()
            }
            _ => Vec::new(),
        })
        .collect()
}

fn aval_blocks(
    harness: &Harness,
    avals: &[(String, Target)],
    tasks: &TasksByFolder,
) -> BTreeMap<String, String> {
    avals
        .iter()
        .filter_map(|(id, target)| {
            let record = store::load(harness, target).ok()??;
            let listed = aval_tasks(harness, avals, target, tasks);
            Some((id.clone(), aval_block(harness, id, &record, &listed)))
        })
        .collect()
}

fn aval_tasks<'a>(
    harness: &Harness,
    avals: &[(String, Target)],
    target: &Target,
    tasks: &'a TasksByFolder,
) -> Vec<&'a Task> {
    let (folder, only) = match target {
        Target::Project(_) => return Vec::new(),
        Target::Spec(id) => (id, None),
        Target::Story { spec, story } => {
            let members = level_story::members(harness, spec, story).unwrap_or_default();
            (spec, Some(members))
        }
        Target::Task { spec, task } => (spec, Some(vec![task.clone()])),
    };
    let own = own_aval_tasks(harness, avals, folder);
    tasks
        .get(folder)
        .into_iter()
        .flatten()
        .filter(|found| match &only {
            Some(ids) => ids.contains(&found.id),
            None => !own.contains(&found.id),
        })
        .collect()
}

fn aval_block(harness: &Harness, id: &str, record: &Record, tasks: &[&Task]) -> String {
    let step = level::next(harness, &record.target);
    let mut text = format!(
        "### {id}\n\n- Aval: ativo até {}, desde {}.\n",
        record.ate, record.data
    );
    let next = match step {
        Step::Gate { next, .. } => next,
        Step::Stop(reason) => format!("nenhum; {reason}"),
    };
    text.push_str(&format!("- Próximo: {next}\n"));
    text.push_str(&task_lines(harness, tasks));
    text.push_str(&decision_lines(harness, &record.target, &next));
    text.push_str(&loop_lines(
        harness,
        &loop_scope(&record.target),
        Some(&record.data),
    ));
    text.push_str(&format!("- Para continuar: `vostok conduct run {id}`\n"));
    text
}

/// Pastas sem aval próprio que ainda têm tarefa em andamento.
fn open_blocks(
    harness: &Harness,
    avals: &[(String, Target)],
    tasks: &TasksByFolder,
) -> BTreeMap<String, String> {
    let mut blocks = BTreeMap::new();
    for (folder, found) in tasks {
        let spec_has_aval = avals
            .iter()
            .any(|(_, target)| matches!(target, Target::Spec(id) if id == folder));
        if spec_has_aval {
            continue;
        }
        let own = own_aval_tasks(harness, avals, folder);
        let working: Vec<&Task> = found
            .iter()
            .filter(|task| task.status < WORKING_COUNT && !own.contains(&task.id))
            .collect();
        if working.is_empty() {
            continue;
        }
        let text = format!(
            "### {folder}\n\n- Aval: nenhum ativo.\n{}{}",
            task_lines(harness, &working),
            loop_lines(harness, &Scope::Spec(folder.clone()), None)
        );
        blocks.insert(folder.clone(), text);
    }
    blocks
}

fn task_lines(harness: &Harness, tasks: &[&Task]) -> String {
    let mut text = String::new();
    for (index, name) in status_names(harness).iter().enumerate() {
        let ids: Vec<&str> = tasks
            .iter()
            .filter(|task| task.status == index)
            .map(|task| task.id.as_str())
            .collect();
        if !ids.is_empty() {
            text.push_str(&format!("- Tarefas {name}: {}\n", ids.join(", ")));
        }
    }
    for line in tasks.iter().filter_map(|task| task.subtasks.as_ref()) {
        text.push_str(&format!("- Subtarefas: {line}\n"));
    }
    text
}

/// A spec cujo arquivo guarda as decisões do item; no projeto, a citada no próximo passo.
fn decisions_spec<'a>(target: &'a Target, next: &'a str) -> Option<&'a str> {
    match target {
        Target::Spec(id) => Some(id),
        Target::Task { spec, .. } | Target::Story { spec, .. } => Some(spec),
        Target::Project(_) => next.split_whitespace().nth(1),
    }
}

fn decision_lines(harness: &Harness, target: &Target, next: &str) -> String {
    let content = decisions_spec(target, next)
        .and_then(|spec| decision::decisions_path(harness, spec).ok())
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default();
    let rows: Vec<_> = markdown_table_rows(&content)
        .iter()
        .filter_map(|row| decision::row_parts(row))
        .collect();
    if rows.is_empty() {
        return "- Últimas decisões: nenhuma.\n".to_string();
    }
    let mut text = String::from("- Últimas decisões:\n");
    for row in &rows[rows.len().saturating_sub(DECISIONS_SHOWN)..] {
        text.push_str(&format!(
            "  - {} ({}): {}\n",
            row.number,
            row.stage,
            shortened(&row.text)
        ));
    }
    text
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(DECISION_CHARS) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

fn loop_scope(target: &Target) -> Scope {
    match target {
        Target::Project(id) => Scope::Project(id.clone()),
        Target::Spec(id) => Scope::Spec(id.clone()),
        Target::Task { spec, .. } | Target::Story { spec, .. } => Scope::Spec(spec.clone()),
    }
}

fn loop_lines(harness: &Harness, scope: &Scope, since: Option<&str>) -> String {
    let mut open = loops::list(harness, scope);
    if let Some(since) = since {
        open.retain(|found| found.date.as_str() >= since);
    }
    if open.is_empty() {
        return "- Voltas abertas: nenhuma.\n".to_string();
    }
    let mut text = String::from("- Voltas abertas:\n");
    for found in open.iter().rev().take(LOOPS_SHOWN) {
        text.push_str(&format!(
            "  - {} em {}: {} de {} ({})\n",
            found.signal.key(),
            found.target,
            found.count,
            found.limit,
            found.date
        ));
    }
    if open.len() > LOOPS_SHOWN {
        text.push_str(&format!("  - e mais {}.\n", open.len() - LOOPS_SHOWN));
    }
    text
}

fn joined(blocks: &[&str]) -> String {
    format!("{HEADING}{}", blocks.join("\n"))
}

fn left_out(count: usize, id: &str) -> String {
    format!("Ficaram de fora {count} item(ns); o próximo está em {id}.\n")
}

/// Os primeiros blocos por ID que cabem em `budget`, com a sobra contada na última linha.
fn fit(blocks: &BTreeMap<String, String>, budget: usize) -> String {
    let ids: Vec<&str> = blocks.keys().map(String::as_str).collect();
    let texts: Vec<&str> = blocks.values().map(String::as_str).collect();
    let all = joined(&texts);
    if all.chars().count() <= budget {
        return all;
    }
    let mut shown = 0;
    while shown + 1 < texts.len() {
        let rest = left_out(texts.len() - shown - 1, ids[shown + 1]);
        let size = joined(&texts[..=shown]).chars().count() + rest.chars().count();
        if size > budget {
            break;
        }
        shown += 1;
    }
    let mut text = joined(&texts[..shown]);
    text.push_str(&left_out(texts.len() - shown, ids[shown]));
    text
}
