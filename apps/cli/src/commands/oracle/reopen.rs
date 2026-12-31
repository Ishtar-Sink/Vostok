//! Reabre tarefas concluídas, devolve a spec entregue a `planned` e anula o aceite da história numa
//! gravação só: tudo é montado em cópias, e os originais só mudam no fim (SPEC-110, RF-24, RF-25,
//! RN-11; SPEC-115, RF-21, RF-22).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};

use crate::commands::autonomy::conduct::recorded_end;
use crate::commands::autonomy::record::{Record, Target};
use crate::commands::autonomy::store::{self, Pending, Write};
use crate::commands::autonomy::{level_spec, level_task};
use crate::commands::metrics::cursors::Lock;
use crate::commands::quick::task_ref::{folder_of, is_quick_id, joined};
use crate::commands::spec::{frontmatter_put, record_status};
use crate::commands::story::store as story_store;
use crate::commands::task::{
    layout, reset_results, status_of, utc_now, TaskDoc, Tasks, REVIEWS_FILE,
};
use crate::commands::task_cancel::refined_spec;
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get, frontmatter_set};

const STAGING_DIR: &str = "reabertura";
const SPEC_COPY_DIR: &str = "spec";
/// Trecho do fim gravado quando a spec ou a tarefa chega ao `ate`.
const REACHED_TEXT: &str = " chegou a ";
const REOPEN_STEP: &str = "reabertura";
const TEMP_ENDING: &str = ".tmp";
/// Sufixo do temporário da troca de arquivos da própria gravação.
const OLD_TEMP_ENDING: &str = ".aval.tmp";

/// Uma tarefa e a cópia de trabalho dela, apagada ao sair de escopo.
struct TaskCopy {
    id: String,
    original: PathBuf,
    copy: PathBuf,
}

impl TaskCopy {
    fn create(tasks: &Tasks, spec: &str, id: &str) -> Result<Self> {
        let original = folder_of(&tasks.tasks_root, spec, id);
        let copy = store::state_dir(&tasks.harness)
            .join(STAGING_DIR)
            .join(joined(spec, id, "/"));
        remove_leftover(&copy)?;
        let task = TaskCopy {
            id: id.to_string(),
            original,
            copy,
        };
        create_dir(&task.copy)?;
        for name in file_names(&task.original)? {
            self::copy(&task.original.join(&name), &task.copy.join(&name))?;
        }
        Ok(task)
    }
}

impl Drop for TaskCopy {
    fn drop(&mut self) {
        // A sobra não atrapalha: a próxima reabertura apaga a pasta antes de copiar.
        let _ = fs::remove_dir_all(&self.copy);
    }
}

/// A spec e a cópia dela, guardada na pasta da primeira tarefa, que a apaga.
struct SpecCopy {
    original: PathBuf,
    copy: PathBuf,
}

impl SpecCopy {
    fn create(harness: &Harness, spec: &str, first: &TaskCopy) -> Result<Option<Self>> {
        let Some(original) = spec_of_task(harness, spec)? else {
            return Ok(None);
        };
        let dir = first.copy.join(SPEC_COPY_DIR);
        create_dir(&dir)?;
        let copy = dir.join(original.file_name().unwrap_or_default());
        self::copy(&original, &copy)?;
        Ok(Some(SpecCopy { original, copy }))
    }
}

fn create_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)
        .with_context(|| format!("não foi possível criar {}; nada foi gravado", dir.display()))
}

fn remove_leftover(dir: &Path) -> Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error).with_context(|| {
            format!(
                "não foi possível apagar {}; nada foi gravado",
                dir.display()
            )
        }),
        _ => Ok(()),
    }
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to)
        .with_context(|| format!("não foi possível copiar {}", from.display()))
        .map(|_| ())
}

/// Arquivos soltos da pasta, em ordem; as evidências ficam em subpasta e não entram.
fn file_names(dir: &Path) -> Result<Vec<String>> {
    let entries =
        fs::read_dir(dir).with_context(|| format!("não foi possível ler {}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        // A sobra de uma queda pode estar cortada, e lê-la como texto travaria a repetição.
        .filter(|name| !is_leftover(name))
        .collect();
    names.sort();
    Ok(names)
}

fn is_leftover(name: &str) -> bool {
    name.ends_with(OLD_TEMP_ENDING) || (name.starts_with('.') && name.ends_with(TEMP_ENDING))
}

pub(super) fn spec_of_task(harness: &Harness, spec: &str) -> Result<Option<PathBuf>> {
    if is_quick_id(spec) {
        return Ok(None);
    }
    refined_spec(harness, spec)
}

fn spec_status(harness: &Harness, key: &str) -> Result<String> {
    config_get(&harness.config_file("specs.yml"), &format!("status.{key}"))
}

fn send_spec_back(harness: &Harness, copy: &Path) -> Result<()> {
    if frontmatter_get(copy, "status")? != spec_status(harness, "implemented")? {
        return Ok(());
    }
    let planned = spec_status(harness, "planned")?;
    frontmatter_set(copy, "status", &planned)?;
    frontmatter_put(copy, "updated_at", &utc_now())?;
    record_status(copy, &planned)
}

/// Texto gravado, ou vazio para o arquivo que só a cópia tem.
fn text_or_empty(path: &Path) -> Result<String> {
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).with_context(|| format!("não foi possível ler {}", path.display()))
}

fn pending_of(original: &Path, copy: &Path) -> Result<Pending> {
    Ok(Pending {
        path: original.to_path_buf(),
        original: text_or_empty(original)?,
        updated: text_or_empty(copy)?,
    })
}

/// Os arquivos de fora das tarefas que a reabertura grava.
struct Outside {
    spec: Option<PathBuf>,
    story: Option<PathBuf>,
}

/// Lugar do arquivo na gravação: a recusa primeiro, para uma queda não a perder; depois a história,
/// para um aceite velho não voltar a valer; e o status por último, para a tarefa só deixar de estar
/// concluída com o resto já gravado.
fn write_rank(path: &Path, outside: &Outside) -> usize {
    if outside.story.as_deref() == Some(path) {
        return 1;
    }
    if outside.spec.as_deref() == Some(path) {
        return 2;
    }
    let layout = layout();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if name == REVIEWS_FILE {
        0
    } else if name == layout.readme {
        4
    } else if name == layout.record {
        5
    } else if name == layout.state {
        6
    } else {
        3
    }
}

fn order_pending(files: &mut [Pending], outside: &Outside) {
    files.sort_by_key(|item| write_rank(&item.path, outside));
}

fn task_pending(task: &TaskCopy) -> Result<Vec<Pending>> {
    file_names(&task.copy)?
        .iter()
        .map(|name| pending_of(&task.original.join(name), &task.copy.join(name)))
        .collect()
}

/// O aval terminou porque o item chegou ao destino. O projeto que saiu de `clear` ou mudou também grava
/// um fim, e esse não volta: seria um aval que o usuário não deu.
fn ended_at_destination(record: &Record) -> bool {
    recorded_end(Some(record)).is_some_and(|reason| reason.contains(REACHED_TEXT))
}

/// Os avais da spec e das tarefas que terminaram e voltam a ter destino à frente. O do projeto não
/// grava o fim ao chegar ao destino, e segue ativo.
fn ended_avals(
    tasks: &Tasks,
    spec: &str,
    task_copies: &[TaskCopy],
    spec_copy: Option<&SpecCopy>,
) -> Result<Vec<Record>> {
    let harness = &tasks.harness;
    let mut found = Vec::new();
    let mut revive = |target: Target, reached: &dyn Fn(&str) -> Result<bool>| -> Result<()> {
        let Some(mut record) = store::load(harness, &target)? else {
            return Ok(());
        };
        if ended_at_destination(&record) && !reached(&record.ate)? {
            record.reactivate();
            found.push(record);
        }
        Ok(())
    };
    if let Some(SpecCopy { copy, .. }) = spec_copy {
        let cycle = level_spec::cycle(harness)?;
        let status = frontmatter_get(copy, "status")?;
        // Spec fora do ciclo (cancelada) não tem destino à frente.
        if cycle.contains(&status) {
            revive(Target::Spec(spec.into()), &|ate| {
                level_spec::reached(&cycle, &status, ate)
            })?;
        }
    }
    for task in task_copies {
        let target = Target::Task {
            spec: spec.into(),
            task: task.id.clone(),
        };
        let status = status_of(&task.copy);
        revive(target, &|ate| level_task::reached(harness, &status, ate))?;
    }
    Ok(found)
}

/// Põe o aval no texto já mudado do arquivo dele.
fn add_aval(harness: &Harness, record: Record, files: &mut [Pending]) -> Result<()> {
    let path = store::location(harness, &record.target)?;
    let write = Write::Replace(record);
    let item = files
        .iter_mut()
        .find(|item| item.path == path)
        .ok_or_else(|| {
            anyhow!(
                "o aval de {} está fora dos arquivos da reabertura; nada foi gravado",
                write.record().target.id()
            )
        })?;
    item.updated = store::render(&path, &item.updated, &write)?;
    Ok(())
}

/// O que reabrir numa gravação só.
pub(crate) struct Reopening<'a> {
    pub(crate) spec: &'a str,
    pub(crate) tasks: &'a [String],
    pub(crate) reason: &'a str,
    /// O arquivo da história já decidido; sem ele, o aceite que valia é anulado.
    pub(crate) story: Option<Pending>,
}

/// O arquivo da história da tarefa, com o aceite anulado; `None` na tarefa sem história.
fn voided_story(
    tasks: &Tasks,
    spec: &str,
    ids: &[String],
    reason: &str,
) -> Result<Option<Pending>> {
    let Some(first) = ids.first() else {
        return Ok(None);
    };
    let folder = folder_of(&tasks.tasks_root, spec, first);
    let story = TaskDoc::at(&folder).get("story").unwrap_or_default();
    if story.trim().is_empty() {
        return Ok(None);
    }
    let records = story_store::load(&tasks.tasks_root.join(spec))?;
    let record = records.iter().find(|record| record.id == story.trim());
    Ok(record.map(|record| record.voided(ids, reason)))
}

/// Reabre a tarefa concluída por `reason`; `edit` acrescenta, na cópia, o que motivou a reabertura.
/// Numa falha, nenhum arquivo muda.
pub(crate) fn reopen(
    tasks: &Tasks,
    ids: (&str, &str),
    reason: &str,
    edit: impl Fn(&Path) -> Result<()>,
) -> Result<()> {
    let lock = store::lock(&tasks.harness)?;
    let request = Reopening {
        spec: ids.0,
        tasks: &[ids.1.to_string()],
        reason,
        story: None,
    };
    reopen_locked(tasks, &lock, request, edit)
}

/// A reabertura de quem já tem a trava do aval, que não pode ser pega duas vezes.
pub(crate) fn reopen_locked(
    tasks: &Tasks,
    _lock: &Lock,
    request: Reopening,
    edit: impl Fn(&Path) -> Result<()>,
) -> Result<()> {
    let harness = &tasks.harness;
    let story = match request.story {
        Some(decided) => Some(decided),
        None => voided_story(tasks, request.spec, request.tasks, request.reason)?,
    };
    let mut copies = Vec::new();
    for id in request.tasks {
        copies.push(TaskCopy::create(tasks, request.spec, id)?);
    }
    let first = copies.first();
    let first = first.ok_or_else(|| anyhow!("nenhuma tarefa a reabrir; nada foi gravado"))?;
    let spec = SpecCopy::create(harness, request.spec, first)?;
    let mut files = Vec::new();
    for task in &copies {
        restart(tasks, &task.copy, request.reason)?;
        edit(&task.copy)?;
        files.extend(task_pending(task)?);
    }
    let outside = Outside {
        spec: spec.as_ref().map(|spec| spec.original.clone()),
        story: story.as_ref().map(|story| story.path.clone()),
    };
    files.extend(story);
    if let Some(spec) = &spec {
        send_spec_back(harness, &spec.copy)?;
        files.push(pending_of(&spec.original, &spec.copy)?);
    }
    for record in ended_avals(tasks, request.spec, &copies, spec.as_ref())? {
        add_aval(harness, record, &mut files)?;
    }
    files.retain(|item| item.original != item.updated);
    order_pending(&mut files, &outside);
    store::commit(&files)
}

/// Põe a cópia da tarefa de volta em execução, sem os resultados.
fn restart(tasks: &Tasks, copy: &Path, reason: &str) -> Result<()> {
    let in_progress = &tasks.status.in_progress;
    reset_results(copy)?;
    TaskDoc::at(copy).set("status", in_progress)?;
    tasks.record_step(copy, REOPEN_STEP, in_progress, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(path: &str) -> Pending {
        Pending {
            path: PathBuf::from(path),
            original: String::new(),
            updated: String::new(),
        }
    }

    #[test]
    fn refusal_is_written_first_and_state_last() {
        let layout = layout();
        let task = |name: &str| format!("tarefa/{name}");
        let spec = "specs/SPEC-001.md";
        let story = "historias/STO-01.yml";
        let mut files = [
            pending(&task(&layout.state)),
            pending(&task(&layout.record)),
            pending(spec),
            pending(story),
            pending(&task(&layout.readme)),
            pending(&task("verificacao.md")),
            pending(&task(REVIEWS_FILE)),
        ];
        let outside = Outside {
            spec: Some(spec.into()),
            story: Some(story.into()),
        };
        order_pending(&mut files, &outside);
        let names: Vec<String> = files
            .iter()
            .map(|item| item.path.to_string_lossy().into_owned())
            .collect();
        let expected = [
            task(REVIEWS_FILE),
            story.to_string(),
            spec.to_string(),
            task("verificacao.md"),
            task(&layout.readme),
            task(&layout.record),
            task(&layout.state),
        ];
        assert_eq!(names, expected);
    }
}
