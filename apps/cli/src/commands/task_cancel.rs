//! Tarefa cancelada (SPEC-119): a regra única de tarefa fechada, `done` ou `cancelled`, usada pela onda, pelas dependências, pela spec `implemented` e pela condução.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};

use crate::commands::quick::{cancellation, task_ref};
use crate::commands::story::closing::{self, Closing};
use crate::commands::story::state::Board;
use crate::commands::task::{
    escape_pipes, id_list, markdown_files, status_of, task_entries, task_id_of, utc_now,
    waiting_of, write_waiting, Statuses, TaskDoc, Tasks,
};
use crate::commands::task_cancel_rollback::{self, RollbackRequest};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get, frontmatter_set, yaml_escape};

/// Status de cancelada do harness instalado antes da chave `status.cancelled` (SPEC-119).
const CANCELLED_DEFAULT: &str = "cancelled";

/// Status de cancelada de `config/tasks.yml`, ou o padrão quando a chave não existe.
pub(crate) fn cancelled_status(harness: &Harness) -> String {
    config_get(&harness.config_file("tasks.yml"), "status.cancelled")
        .unwrap_or_else(|_| CANCELLED_DEFAULT.to_string())
}

/// Tarefa fechada: concluída ou cancelada.
pub(crate) fn is_closed(status: &str, done: &str, cancelled: &str) -> bool {
    status == done || status == cancelled
}

/// Spec entregue: todas as tarefas fechadas e ao menos uma concluída (RF-10, RN-05).
pub(crate) fn spec_delivered(statuses: &[String], done: &str, cancelled: &str) -> bool {
    statuses.iter().all(|s| is_closed(s, done, cancelled)) && statuses.iter().any(|s| s == done)
}

impl Statuses {
    /// Tarefa fechada pelos status configurados.
    pub(crate) fn closed(&self, status: &str) -> bool {
        is_closed(status, &self.done, &self.cancelled)
    }
}

/// Status de uma onda a partir dos status das suas tarefas.
pub(crate) fn wave_status(statuses: &[String], status: &Statuses) -> String {
    let any = |name: &String| statuses.contains(name);
    if statuses.iter().all(|s| status.closed(s)) {
        status.done.clone()
    } else if any(&status.blocked) {
        status.blocked.clone()
    } else if any(&status.queued)
        || any(&status.in_progress)
        || any(&status.awaiting_review)
        || any(&status.executed)
        || any(&status.validating)
        || any(&status.done)
    {
        status.in_progress.clone()
    } else if statuses
        .iter()
        .all(|s| *s == status.approved || *s == status.cancelled)
    {
        status.approved.clone()
    } else {
        status.pending.clone()
    }
}

/// Argumentos do `vostok task cancel`.
#[derive(Debug, clap::Args)]
pub struct CancelArgs {
    /// Spec planejada das tarefas.
    pub spec_id: String,
    /// Tarefas a cancelar.
    #[arg(required = true)]
    pub task_ids: Vec<String>,
    /// Motivo do cancelamento, gravado em cada tarefa.
    #[arg(long = "reason", visible_alias = "motivo", allow_hyphen_values = true)]
    pub reason: Option<String>,
    /// Lista os arquivos do Mudar das tarefas com mudança sem commit, sem cancelar.
    #[arg(long)]
    pub rollback: bool,
    /// Aplica o rollback listado.
    #[arg(long = "confirm", visible_alias = "confirmar", requires = "rollback")]
    pub confirm: bool,
    /// Com --confirm, a versão impressa pela lista do rollback.
    #[arg(long, requires = "confirm")]
    pub version: Option<String>,
}

/// `vostok task cancel`: cancela as tarefas citadas ou cuida do rollback delas.
pub(crate) fn run(tasks: &Tasks, args: CancelArgs) -> Result<()> {
    let mut ids: Vec<String> = Vec::new();
    for id in args.task_ids {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if args.rollback {
        let request = RollbackRequest {
            confirm: args.confirm,
            version: args.version.as_deref(),
        };
        return task_cancel_rollback::run(tasks, &args.spec_id, &ids, &request);
    }
    cancel(tasks, &args.spec_id, &ids, args.reason.as_deref())
}

/// Confere tudo antes de gravar: uma recusa não muda nenhum arquivo (RNF-02).
fn cancel(tasks: &Tasks, spec_id: &str, ids: &[String], reason: Option<&str>) -> Result<()> {
    let reason = reason
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if reason.is_empty() {
        bail!("o cancelamento precisa do motivo em --motivo; nada foi alterado");
    }
    if task_ref::is_quick_id(spec_id) {
        return cancellation::run(tasks, spec_id, ids, &reason);
    }
    refuse_spec_outside_planned(&tasks.harness, spec_id)?;
    let files = cited_tasks(tasks, spec_id, ids)?;
    let entries = task_entries(&tasks.tasks_root.join(spec_id))?;
    refuse_dependents(tasks, ids, &entries)?;
    refuse_all_cancelled(tasks, spec_id, ids, &entries)?;
    task_cancel_rollback::refuse_dirty(tasks, spec_id, &files)?;
    Board::read(tasks, spec_id)?;
    for file in &files {
        write_cancelled(tasks, file, &reason)?;
    }
    print_result(tasks, spec_id, ids, &entries)
}

fn refuse_spec_outside_planned(harness: &Harness, spec_id: &str) -> Result<()> {
    let Some(spec) = refined_spec(harness, spec_id)? else {
        bail!("spec {spec_id} não encontrada; nada foi alterado");
    };
    let planned = config_get(&harness.config_file("specs.yml"), "status.planned")?;
    let status = frontmatter_get(&spec, "status").unwrap_or_default();
    if status != planned {
        bail!("a {spec_id} está {status}; só tarefas de spec {planned} são canceladas; nada foi alterado");
    }
    Ok(())
}

/// Arquivos das tarefas citadas, recusando a inexistente e a fechada.
fn cited_tasks(tasks: &Tasks, spec_id: &str, ids: &[String]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for id in ids {
        let file = tasks
            .find_task(spec_id, id)
            .map_err(|error| anyhow!("{error}; nada foi alterado"))?;
        let status = status_of(&file);
        if tasks.status.closed(&status) {
            bail!("a {id} está {status}; tarefa concluída ou cancelada não é cancelada; nada foi alterado");
        }
        files.push(file);
    }
    Ok(files)
}

fn refuse_dependents(tasks: &Tasks, ids: &[String], entries: &[PathBuf]) -> Result<()> {
    let mut dependents = Vec::new();
    for file in entries {
        let id = task_id_of(file);
        if ids.contains(&id) || status_of(file) == tasks.status.cancelled {
            continue;
        }
        let mut blockers = id_list(file, "depends_on");
        blockers.extend(id_list(file, "closes_after"));
        for blocker in blockers.iter().filter(|blocker| ids.contains(blocker)) {
            let entry = format!("{id} (de {blocker})");
            if !dependents.contains(&entry) {
                dependents.push(entry);
            }
        }
    }
    if dependents.is_empty() {
        return Ok(());
    }
    bail!(
        "tarefas fora da lista dependem das citadas: {}. Inclua-as no cancelamento ou ajuste as dependências; nada foi alterado",
        dependents.join(", ")
    )
}

/// Spec sem tarefa ativa não segue por aqui: o caminho é o cancelamento da spec (RN-05).
fn refuse_all_cancelled(
    tasks: &Tasks,
    spec_id: &str,
    ids: &[String],
    entries: &[PathBuf],
) -> Result<()> {
    let all = entries
        .iter()
        .all(|file| ids.contains(&task_id_of(file)) || status_of(file) == tasks.status.cancelled);
    if all {
        bail!("todas as tarefas da {spec_id} ficariam canceladas; para tirar a spec do caminho, use o vostok spec cancel (skill cancel-spec); nada foi alterado");
    }
    Ok(())
}

pub(crate) fn write_cancelled(tasks: &Tasks, file: &Path, reason: &str) -> Result<()> {
    let cancelled = &tasks.status.cancelled;
    let doc = TaskDoc::at(file);
    doc.set("status", cancelled)?;
    doc.put("cancelled_at", &utc_now())?;
    doc.put("cancel_reason", &format!("\"{}\"", yaml_escape(reason)))?;
    if !waiting_of(file).is_empty() {
        write_waiting(file, &[], "")?;
    }
    tasks.append_record_row(file, "cancelamento", cancelled, reason)
}

/// As três linhas do contrato, com os status relidos depois da gravação.
fn print_result(tasks: &Tasks, spec_id: &str, ids: &[String], entries: &[PathBuf]) -> Result<()> {
    let status = &tasks.status;
    println!(
        "Tarefas de {spec_id} canceladas: {} (status '{}').",
        ids.join(", "),
        status.cancelled
    );
    let undelivered = undelivered_ids(entries, &status.cancelled);
    println!(
        "IDs sem entrega por cancelamento: {}.",
        list_or(&undelivered, "nenhum")
    );
    let none_left = "Tarefas não canceladas e não concluídas: nenhuma.";
    let last = match closing::settle(tasks, spec_id)? {
        Closing::OpenTasks(open) => format!(
            "Tarefas não canceladas e não concluídas: {}.",
            list_or(&open, "nenhuma")
        ),
        Closing::Waiting(stories) => {
            format!("{none_left} Faltam aceites: {}.", stories.join(", "))
        }
        Closing::Implemented(status) => format!("{none_left} Spec marcada como '{status}'."),
    };
    println!("{last}");
    Ok(())
}

fn list_or(items: &[String], empty: &str) -> String {
    if items.is_empty() {
        empty.to_string()
    } else {
        items.join(", ")
    }
}

/// Spec refinada com o `id` informado no front-matter.
pub(crate) fn refined_spec(harness: &Harness, spec: &str) -> Result<Option<PathBuf>> {
    let dir = harness.path("specs")?.join(config_get(
        &harness.config_file("specs.yml"),
        "refined_dir",
    )?);
    Ok(markdown_files(&dir)
        .unwrap_or_default()
        .into_iter()
        .find(|file| frontmatter_get(file, "id").is_ok_and(|id| id == spec)))
}

/// Marca a spec como `implemented`, com a data e o histórico de status; devolve o nome do status.
pub(crate) fn mark_implemented(harness: &Harness, spec: &str) -> Result<String> {
    let implemented = config_get(&harness.config_file("specs.yml"), "status.implemented")?;
    let spec_file = refined_spec(harness, spec)?.ok_or_else(|| {
        anyhow!("a spec {spec} não foi encontrada para marcar como '{implemented}'")
    })?;
    frontmatter_set(&spec_file, "status", &implemented)?;
    crate::commands::spec::frontmatter_put(&spec_file, "updated_at", &utc_now())?;
    crate::commands::spec::record_status(&spec_file, &implemented)?;
    Ok(implemented)
}

/// ID e motivo de cada tarefa cancelada, em ordem.
pub(crate) fn cancelled_tasks(entries: &[PathBuf], cancelled: &str) -> Vec<(String, String)> {
    entries
        .iter()
        .filter(|file| status_of(file) == cancelled)
        .map(|file| {
            let reason = TaskDoc::at(file).get("cancel_reason").unwrap_or_default();
            (task_id_of(file), reason)
        })
        .collect()
}

/// IDs cobertos só por tarefas canceladas (RN-04).
pub(crate) fn undelivered_ids(entries: &[PathBuf], cancelled: &str) -> Vec<String> {
    let tasks: Vec<(String, Vec<String>)> = entries
        .iter()
        .map(|file| (status_of(file), id_list(file, "covers")))
        .collect();
    undelivered_from(&tasks, cancelled)
}

/// IDs das tarefas canceladas, na ordem de aparição e sem repetição, que nenhuma tarefa não
/// cancelada cobre; cada par é (status, IDs cobertos).
pub(crate) fn undelivered_from(tasks: &[(String, Vec<String>)], cancelled: &str) -> Vec<String> {
    let covered = |id: &String| {
        tasks
            .iter()
            .any(|(status, covers)| status != cancelled && covers.contains(id))
    };
    let mut ids: Vec<String> = Vec::new();
    for (_, covers) in tasks.iter().filter(|(status, _)| status == cancelled) {
        for id in covers {
            if !ids.contains(id) && !covered(id) {
                ids.push(id.clone());
            }
        }
    }
    ids
}

/// Bloco das canceladas no `vostok task status`, vazio sem tarefa cancelada (RF-13).
pub(crate) fn status_block(spec: &str, entries: &[PathBuf], cancelled: &str) -> String {
    let rows = cancelled_tasks(entries, cancelled);
    if rows.is_empty() {
        return String::new();
    }
    let mut text = format!("\n### Canceladas da {spec}\n\n| Tarefa | Motivo |\n|---|---|\n");
    for (id, reason) in rows {
        text.push_str(&format!("| {id} | {} |\n", escape_pipes(&reason)));
    }
    let undelivered = undelivered_ids(entries, cancelled);
    text.push_str(&format!(
        "IDs sem entrega por cancelamento: {}.\n",
        list_or(&undelivered, "nenhum")
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statuses() -> Statuses {
        Statuses {
            pending: "pending".into(),
            approved: "approved".into(),
            queued: "queued".into(),
            in_progress: "in_progress".into(),
            awaiting_review: "awaiting_review".into(),
            executed: "executed".into(),
            validating: "validating".into(),
            blocked: "blocked".into(),
            done: "done".into(),
            cancelled: "cancelled".into(),
        }
    }

    #[test]
    fn wave_status_follows_the_task_statuses() {
        let status = statuses();
        let of = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            wave_status(&list, &status)
        };
        assert_eq!(of(&["done", "done"]), "done");
        assert_eq!(of(&["done", "blocked", "pending"]), "blocked");
        assert_eq!(of(&["approved", "in_progress"]), "in_progress");
        assert_eq!(of(&["approved", "validating"]), "in_progress");
        assert_eq!(of(&["approved", "executed"]), "in_progress");
        assert_eq!(of(&["approved", "queued"]), "in_progress");
        assert_eq!(of(&["approved", "awaiting_review"]), "in_progress");
        assert_eq!(of(&["done", "pending"]), "in_progress");
        assert_eq!(of(&["approved", "approved"]), "approved");
        assert_eq!(of(&["approved", "pending"]), "pending");
        assert_eq!(of(&["pending", "pending"]), "pending");
        assert_eq!(of(&["done", "cancelled"]), "done");
        assert_eq!(of(&["cancelled", "cancelled"]), "done");
        assert_eq!(of(&["cancelled", "approved"]), "approved");
        assert_eq!(of(&["cancelled", "pending"]), "pending");
        assert_eq!(of(&["done", "cancelled", "pending"]), "in_progress");
    }

    #[test]
    fn closed_tasks_are_done_or_cancelled() {
        assert!(is_closed("done", "done", "cancelled"));
        assert!(is_closed("cancelled", "done", "cancelled"));
        assert!(!is_closed("pending", "done", "cancelled"));
        assert!(!is_closed("blocked", "done", "cancelled"));
    }

    #[test]
    fn spec_is_delivered_with_closed_tasks_and_one_done() {
        let of = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            spec_delivered(&list, "done", "cancelled")
        };
        assert!(of(&["done", "cancelled"]));
        assert!(!of(&["cancelled", "cancelled"]));
        assert!(!of(&["done", "pending"]));
        assert!(!of(&[]));
    }
}
