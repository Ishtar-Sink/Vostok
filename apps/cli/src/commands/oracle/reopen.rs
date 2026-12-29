//! Reabre uma tarefa concluída e devolve a spec entregue a `planned` numa gravação só: tudo é
//! montado numa cópia, e os originais só mudam no fim (SPEC-110, RF-24, RF-25, RN-11).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};

use crate::commands::autonomy::conduct::recorded_end;
use crate::commands::autonomy::record::{Record, Target};
use crate::commands::autonomy::store::{self, Pending, Write};
use crate::commands::autonomy::{level_spec, level_task};
use crate::commands::finalize::CONTENT_FILE;
use crate::commands::quick::task_ref::{folder_of, is_quick_id, joined};
use crate::commands::spec::{frontmatter_put, record_status};
use crate::commands::task::{
    layout, reset_results, status_of, task_entries, task_id_of, utc_now, TaskDoc, Tasks,
    REVIEWS_FILE,
};
use crate::commands::task_cancel::refined_spec;
use crate::commands::task_detail::dependencies_of;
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

/// Cópia de trabalho da tarefa e da spec, apagada ao sair de escopo.
struct Staging {
    task: PathBuf,
    /// A spec original e a cópia dela.
    spec: Option<(PathBuf, PathBuf)>,
}

impl Staging {
    fn create(tasks: &Tasks, ids: (&str, &str), original: &Path) -> Result<Self> {
        let harness = &tasks.harness;
        let task = store::state_dir(harness)
            .join(STAGING_DIR)
            .join(joined(ids.0, ids.1, "/"));
        remove_leftover(&task)?;
        let mut staging = Staging { task, spec: None };
        fs::create_dir_all(staging.task.join(SPEC_COPY_DIR)).with_context(|| {
            format!(
                "não foi possível criar {}; nada foi gravado",
                staging.task.display()
            )
        })?;
        for name in file_names(original)? {
            copy(&original.join(&name), &staging.task.join(&name))?;
        }
        if let Some(spec) = spec_of_task(harness, ids.0)? {
            let name = spec.file_name().unwrap_or_default();
            let target = staging.task.join(SPEC_COPY_DIR).join(name);
            copy(&spec, &target)?;
            staging.spec = Some((spec, target));
        }
        Ok(staging)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // A sobra não atrapalha: a próxima reabertura apaga a pasta antes de copiar.
        let _ = fs::remove_dir_all(&self.task);
    }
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

fn spec_of_task(harness: &Harness, spec: &str) -> Result<Option<PathBuf>> {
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

/// Lugar do arquivo na gravação: a recusa primeiro, para uma queda não a perder, e o status por
/// último, para a tarefa só deixar de estar concluída com o resto já gravado.
fn write_rank(path: &Path, spec: Option<&Path>) -> usize {
    if Some(path) == spec {
        return 1;
    }
    let layout = layout();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if name == REVIEWS_FILE {
        0
    } else if name == layout.readme {
        3
    } else if name == layout.record {
        4
    } else if name == layout.state {
        5
    } else {
        2
    }
}

fn order_pending(files: &mut [Pending], spec: Option<&Path>) {
    files.sort_by_key(|item| write_rank(&item.path, spec));
}

fn task_pending(folder: &Path, copy: &Path) -> Result<Vec<Pending>> {
    file_names(copy)?
        .iter()
        .map(|name| pending_of(&folder.join(name), &copy.join(name)))
        .collect()
}

/// O aval terminou porque o item chegou ao destino. O projeto que saiu de `clear` ou mudou também grava
/// um fim, e esse não volta: seria um aval que o usuário não deu.
fn ended_at_destination(record: &Record) -> bool {
    recorded_end(Some(record)).is_some_and(|reason| reason.contains(REACHED_TEXT))
}

/// Os avais da spec e da tarefa que terminaram e voltam a ter destino à frente. O do projeto não
/// grava o fim ao chegar ao destino, e segue ativo.
fn ended_avals(tasks: &Tasks, ids: (&str, &str), staging: &Staging) -> Result<Vec<Record>> {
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
    if let Some((_, copy)) = &staging.spec {
        let cycle = level_spec::cycle(harness)?;
        let status = frontmatter_get(copy, "status")?;
        // Spec fora do ciclo (cancelada) não tem destino à frente.
        if cycle.contains(&status) {
            revive(Target::Spec(ids.0.into()), &|ate| {
                level_spec::reached(&cycle, &status, ate)
            })?;
        }
    }
    let target = Target::Task {
        spec: ids.0.into(),
        task: ids.1.into(),
    };
    let status = status_of(&staging.task);
    revive(target, &|ate| level_task::reached(harness, &status, ate))?;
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

/// Reabre a tarefa concluída por `reason`; `edit` acrescenta, na cópia, o que motivou a reabertura.
/// Numa falha, nenhum arquivo muda.
pub(crate) fn reopen(
    tasks: &Tasks,
    ids: (&str, &str),
    reason: &str,
    edit: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let harness = &tasks.harness;
    let _lock = store::lock(harness)?;
    let folder = folder_of(&tasks.tasks_root, ids.0, ids.1);
    let staging = Staging::create(tasks, ids, &folder)?;
    let in_progress = &tasks.status.in_progress;
    reset_results(&staging.task)?;
    TaskDoc::at(&staging.task).set("status", in_progress)?;
    tasks.record_step(&staging.task, REOPEN_STEP, in_progress, reason)?;
    edit(&staging.task)?;
    let mut files = Vec::new();
    if let Some((original, copy)) = &staging.spec {
        send_spec_back(harness, copy)?;
        files.push(pending_of(original, copy)?);
    }
    files.extend(task_pending(&folder, &staging.task)?);
    for record in ended_avals(tasks, ids, &staging)? {
        add_aval(harness, record, &mut files)?;
    }
    files.retain(|item| item.original != item.updated);
    let spec = staging
        .spec
        .as_ref()
        .map(|(original, _)| original.as_path());
    order_pending(&mut files, spec);
    store::commit(&files)
}

/// Status da tarefa e da spec antes de uma decisão, para dizer o que ela mudou.
pub(crate) struct Before {
    spec: String,
    task: String,
    task_status: String,
    spec_status: Option<String>,
}

fn current_spec_status(tasks: &Tasks, spec: &str) -> Result<Option<String>> {
    let file = spec_of_task(&tasks.harness, spec)?;
    file.map(|file| frontmatter_get(&file, "status"))
        .transpose()
}

impl Before {
    pub(crate) fn of(tasks: &Tasks, spec: &str, task: &str) -> Result<Self> {
        Ok(Before {
            spec: spec.to_string(),
            task: task.to_string(),
            task_status: status_of(&folder_of(&tasks.tasks_root, spec, task)),
            spec_status: current_spec_status(tasks, spec)?,
        })
    }

    /// O que a reabertura mudou e o que ela deixou como estava; vazio sem reabertura.
    pub(crate) fn changes(&self, tasks: &Tasks) -> Result<Vec<String>> {
        let folder = folder_of(&tasks.tasks_root, &self.spec, &self.task);
        let now = status_of(&folder);
        if self.task_status != tasks.status.done || now == self.task_status {
            return Ok(Vec::new());
        }
        let mut lines = vec![format!(
            "{} reaberta: '{}' passou a '{now}'.",
            self.task, self.task_status
        )];
        let started = self.started_dependents(tasks)?;
        let spec_now = current_spec_status(tasks, &self.spec)?;
        let returned = self.spec_status != spec_now;
        if let (true, Some(before), Some(after)) = (returned, &self.spec_status, &spec_now) {
            lines.push(format!("{} voltou de '{before}' a '{after}'.", self.spec));
        }
        if !started.is_empty() {
            lines.push(format!(
                "Dependentes já começadas, sem mudança: {}.",
                started.join(", ")
            ));
        }
        let content = tasks.harness.path("finalize")?;
        let content = content.join(&self.spec).join(CONTENT_FILE);
        if content.is_file() {
            lines.push(format!(
                "O conteúdo da finalização ficou em {}; reveja-o antes de finalizar de novo.",
                content.display()
            ));
        }
        Ok(lines)
    }

    fn started_dependents(&self, tasks: &Tasks) -> Result<Vec<String>> {
        if is_quick_id(&self.spec) {
            return Ok(Vec::new());
        }
        let known = &tasks.status;
        let not_started = [&known.pending, &known.approved, &known.cancelled];
        let mut found = Vec::new();
        for file in task_entries(&tasks.tasks_root.join(&self.spec))? {
            let status = status_of(&file);
            if dependencies_of(&file).contains(&self.task) && !not_started.contains(&&status) {
                found.push(format!("{} ({status})", task_id_of(&file)));
            }
        }
        Ok(found)
    }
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
        let mut files = [
            pending(&task(&layout.state)),
            pending(&task(&layout.record)),
            pending(spec),
            pending(&task(&layout.readme)),
            pending(&task("verificacao.md")),
            pending(&task(REVIEWS_FILE)),
        ];
        order_pending(&mut files, Some(Path::new(spec)));
        let names: Vec<String> = files
            .iter()
            .map(|item| item.path.to_string_lossy().into_owned())
            .collect();
        let expected = [
            task(REVIEWS_FILE),
            spec.to_string(),
            task("verificacao.md"),
            task(&layout.readme),
            task(&layout.record),
            task(&layout.state),
        ];
        assert_eq!(names, expected);
    }
}
