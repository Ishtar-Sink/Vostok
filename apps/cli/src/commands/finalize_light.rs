//! Finalização leve: quando vale, a avulsa e o destino dela (SPEC-108, RF-14 a RF-16).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::commands::finalize::{load_task_folder, problem_list, Finalization, Task, TaskFiles};
use crate::commands::finalize_light_content;
use crate::commands::quick::task_ref::is_quick_id;
use crate::harness::Harness;
use crate::support::{config_get, lexical, markdown_section};

const LIMIT_KEY: &str = "finalize_light_max_tasks";
const DEFAULT_LIMIT: usize = 2;
const MARKER: &str = "<!-- Finalização leve:";
/// Cabeçalho da avulsa, no lugar da spec refinada que ela não tem.
const HEADER_FILE: &str = "pedido.md";
const PUBLISHED_DIR: &str = "tasks";

fn max_tasks(f: &Finalization) -> Result<usize> {
    let Ok(value) = f.spec_setting(LIMIT_KEY) else {
        return Ok(DEFAULT_LIMIT);
    };
    value.parse().with_context(|| {
        format!("'{LIMIT_KEY}' em config/specs.yml precisa ser um número inteiro, não '{value}'")
    })
}

/// A avulsa é sempre leve; a spec, até o limite de tarefas concluídas, todas em pasta.
pub(crate) fn applies(f: &Finalization) -> Result<bool> {
    if is_quick_id(&f.id) {
        return Ok(true);
    }
    if !f.tasks.iter().all(Task::is_folder) {
        return Ok(false);
    }
    Ok(f.tasks.len() <= max_tasks(f)?)
}

pub(crate) fn marker(f: &Finalization) -> String {
    format!(
        "{MARKER} {} ({} tarefas). Montado pela CLI, sem síntese. -->",
        f.id,
        f.tasks.len()
    )
}

pub(crate) fn is_marked(content: &str) -> bool {
    content.starts_with(MARKER)
}

pub(crate) fn content_is_light(f: &Finalization) -> bool {
    f.content_path()
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|content| is_marked(&content))
}

pub(crate) fn subject(id: &str) -> String {
    if is_quick_id(id) {
        format!("a tarefa avulsa {id}")
    } else {
        format!("a spec {id}")
    }
}

pub(crate) fn open_quick(harness: Harness, id: &str) -> Result<Finalization> {
    let tasks_dir = harness.path("tasks")?.join(id);
    let config = harness.config_file("tasks.yml");
    let files = TaskFiles::read(&config);
    if !files.is_folder(&tasks_dir) {
        bail!(
            "tarefa avulsa {id} não encontrada em {}",
            tasks_dir.display()
        );
    }
    let task = load_task_folder(tasks_dir.clone(), &files)?;
    let done = config_get(&config, "status.done")?;
    let status = task.status();
    if status != done {
        bail!(problem_list(
            &format!("{} não pode ser finalizada:", subject(id)),
            &[format!("{id}: status '{status}', não '{done}'")]
        ));
    }
    let finalization = Finalization {
        root: lexical(&harness.path("root")?),
        spec: harness.path("finalize")?.join(id).join(HEADER_FILE),
        id: id.to_string(),
        tasks_dir,
        tasks: vec![task],
        cancelled: Vec::new(),
        harness,
    };
    finalize_light_content::check_texts(&finalization)?;
    write_header(&finalization, &files)?;
    Ok(finalization)
}

/// Linha `chave: valor` do estado, como está escrita.
fn state_line<'a>(state: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}:");
    state.lines().find(|line| line.starts_with(&prefix))
}

/// Grava o cabeçalho que os documentos leem no lugar da spec: título, datas, pedido e critério de
/// pronto.
fn write_header(f: &Finalization, files: &TaskFiles) -> Result<()> {
    let state_path = f.tasks_dir.join(&files.state);
    let state = fs::read_to_string(&state_path)
        .with_context(|| format!("não foi possível ler {}", state_path.display()))?;
    let mut lines = vec!["---".to_string(), format!("id: {}", f.id)];
    lines.extend(state_line(&state, "title").map(str::to_string));
    lines.push(format!("status: {}", f.spec_setting("status.implemented")?));
    lines.extend(state_line(&state, "approved_at").map(str::to_string));
    lines.push("---".to_string());

    let readme = fs::read_to_string(f.tasks_dir.join("README.md")).unwrap_or_default();
    for title in ["Pedido", "Pronto quando"] {
        if let Some(text) = markdown_section(&readme, title) {
            lines.push(format!("\n## {title}\n\n{}", text.trim_matches('\n')));
        }
    }
    fs::create_dir_all(f.content_dir()?)?;
    fs::write(&f.spec, lines.join("\n") + "\n")
        .with_context(|| format!("não foi possível gravar {}", f.spec.display()))
}

pub(crate) fn docs_dir(f: &Finalization) -> Result<PathBuf> {
    let docs = f.harness.path("docs")?;
    Ok(lexical(&docs.join(PUBLISHED_DIR).join(&f.id)))
}

/// A avulsa fica numa pasta com o ID dela, como a tarefa dentro da spec arquivada.
pub(crate) fn tasks_target(f: &Finalization, archive: &Path) -> PathBuf {
    let tasks = archive.join("tasks");
    if is_quick_id(&f.id) {
        tasks.join(&f.id)
    } else {
        tasks
    }
}

pub(crate) fn archived_line(f: &Finalization, archive: &Path) -> String {
    let target = f.rel(archive);
    if is_quick_id(&f.id) {
        format!("Tarefa avulsa {} arquivada em {target}.", f.id)
    } else {
        format!(
            "Spec {} arquivada em {target}, com status 'archived'.",
            f.id
        )
    }
}
