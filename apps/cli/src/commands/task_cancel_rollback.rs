//! Rollback dos arquivos do Mudar das tarefas: lista e desfaz as mudanças sem commit, usado pelo
//! `vostok spec cancel` (a spec inteira) e pelo `vostok task cancel` (só as tarefas citadas).

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Result};

use crate::changes;
use crate::commands::quick::task_ref;
use crate::commands::review;
use crate::commands::shown_version::{self, version_line, version_of};
use crate::commands::task::{status_of, task_id_of, TaskDoc, Tasks};
use crate::harness::Harness;
use crate::support::sha256_hex;

/// Caracteres do commit de origem na lista do rollback.
const SHORT_COMMIT: usize = 7;
/// Marca, na versão do rollback, do arquivo da lista que não existe no disco.
const REMOVED_MARK: &str = "removido";

/// O que o rollback faz com um arquivo; `Restore` leva o commit de origem.
pub(crate) enum RollbackAction {
    Restore(String),
    Remove,
}

pub(crate) struct RollbackItem {
    pub(crate) path: String,
    pub(crate) task: String,
    pub(crate) action: RollbackAction,
}

/// Arquivos do rollback e os que ficam fora dele, com o motivo.
pub(crate) struct Rollback {
    pub(crate) items: Vec<RollbackItem>,
    pub(crate) skipped: Vec<(String, String)>,
}

impl Rollback {
    /// Sem arquivo a desfazer nem arquivo fora do rollback.
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty() && self.skipped.is_empty()
    }
}

/// De quem é o rollback: o texto das mensagens e o comando que mostra a lista.
pub(crate) struct RollbackScope {
    of: String,
    at: String,
    show: String,
}

impl RollbackScope {
    /// Todas as tarefas da spec, pelo `vostok spec cancel`.
    pub(crate) fn spec(spec_id: &str) -> Self {
        Self {
            of: format!("da {spec_id}"),
            at: format!("na {spec_id}"),
            show: format!("vostok spec cancel {spec_id} --rollback"),
        }
    }

    /// Só as tarefas citadas, pelo `vostok task cancel`.
    pub(crate) fn tasks(spec_id: &str, task_ids: &[String]) -> Self {
        if task_ref::is_quick_id(spec_id) {
            return Self {
                of: format!("da {spec_id}"),
                at: format!("na {spec_id}"),
                show: format!("vostok task cancel {spec_id} --rollback"),
            };
        }
        let listed = task_ids.join(", ");
        Self {
            of: format!("de {listed} da {spec_id}"),
            at: format!("em {listed} da {spec_id}"),
            show: format!(
                "vostok task cancel {spec_id} {} --rollback",
                task_ids.join(" ")
            ),
        }
    }
}

/// O que foi pedido: só a lista, ou aplicar com a versão mostrada.
pub(crate) struct RollbackRequest<'a> {
    pub(crate) confirm: bool,
    pub(crate) version: Option<&'a str>,
}

fn git_ok(root: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Commit de início da tarefa, só quando existe no repositório.
fn task_baseline(
    harness: &Harness,
    root: &Path,
    spec_id: &str,
    task_id: &str,
) -> Result<Option<String>> {
    let dir = task_ref::folder_of(&harness.path("tasks")?, spec_id, task_id);
    Ok(TaskDoc::at(&dir)
        .get("baseline_commit")
        .ok()
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty() && sha != "null" && sha != "-")
        .filter(|sha| git_ok(root, &["cat-file", "-e", &format!("{sha}^{{commit}}")])))
}

/// Arquivos do Mudar de `task_ids`, na ordem, com mudança sem commit e o que o rollback faz com cada um.
pub(crate) fn plan(
    harness: &Harness,
    root: &Path,
    spec_id: &str,
    task_ids: &[String],
) -> Result<Rollback> {
    if !git_ok(root, &["rev-parse", "--is-inside-work-tree"]) {
        bail!("o rollback precisa de um repositório git; nada foi alterado");
    }
    let dirty: BTreeSet<String> = changes::dirty_files(root)?
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let mut plan = Rollback {
        items: Vec::new(),
        skipped: Vec::new(),
    };
    for task_id in task_ids {
        let mut baseline = None;
        for path in review::change_paths_of(harness, spec_id, task_id)? {
            let seen = plan.items.iter().any(|item| item.path == path)
                || plan.skipped.iter().any(|(skipped, _)| *skipped == path);
            if !dirty.contains(&path) || seen {
                continue;
            }
            let baseline = match &baseline {
                Some(baseline) => baseline,
                None => baseline.insert(task_baseline(harness, root, spec_id, task_id)?),
            };
            let Some(action) = action_for(root, &path, baseline.as_deref()) else {
                plan.skipped
                    .push((path, format!("a {task_id} não tem baseline_commit")));
                continue;
            };
            plan.items.push(RollbackItem {
                path,
                task: task_id.clone(),
                action,
            });
        }
    }
    Ok(plan)
}

/// Ação do rollback de um arquivo; `None` quando ele é rastreado e a tarefa não tem baseline.
fn action_for(root: &Path, path: &str, baseline: Option<&str>) -> Option<RollbackAction> {
    let tracked = git_ok(root, &["cat-file", "-e", &format!("HEAD:{path}")]);
    match (tracked, baseline) {
        (false, _) => Some(RollbackAction::Remove),
        // Um commit depois do baseline mexeu no arquivo: só a mudança sem commit sai.
        (true, Some(sha)) if git_ok(root, &["diff", "--quiet", sha, "HEAD", "--", path]) => {
            Some(RollbackAction::Restore(sha.to_string()))
        }
        (true, Some(_)) => Some(RollbackAction::Restore("HEAD".to_string())),
        (true, None) => None,
    }
}

/// Rótulo da ação, com o commit de origem cortado em `commit_chars` caracteres.
fn action_label(action: &RollbackAction, commit_chars: usize) -> String {
    match action {
        RollbackAction::Restore(commit) => {
            let commit: String = commit.chars().take(commit_chars).collect();
            format!("restaurar de {commit}")
        }
        RollbackAction::Remove => "remover".to_string(),
    }
}

fn print(plan: &Rollback) {
    for item in &plan.items {
        let action = action_label(&item.action, SHORT_COMMIT);
        println!("- `{}` ({action}): {}", item.path, item.task);
    }
    print_skipped(plan);
}

fn print_skipped(plan: &Rollback) {
    if plan.skipped.is_empty() {
        return;
    }
    println!("Fora do rollback:");
    for (path, reason) in &plan.skipped {
        println!("- `{path}`: {reason}");
    }
}

/// Versão da lista: por arquivo, o caminho, a ação com o commit completo e o SHA-256 do conteúdo
/// atual, ou a marca de removido (RF-12).
fn version(root: &Path, plan: &Rollback) -> Result<String> {
    let mut lines = String::new();
    for item in &plan.items {
        let content = match fs::read(root.join(&item.path)) {
            Ok(bytes) => sha256_hex(&bytes),
            Err(error) if error.kind() == ErrorKind::NotFound => REMOVED_MARK.to_string(),
            Err(error) => bail!(
                "falha ao ler {} para a versão do rollback: {error}; nada foi alterado",
                item.path
            ),
        };
        let action = action_label(&item.action, usize::MAX);
        lines.push_str(&format!("{}\t{action}\t{content}\n", item.path));
    }
    Ok(version_of(lines.as_bytes()))
}

/// Restaura ou remove cada arquivo do rollback.
fn apply(root: &Path, plan: &Rollback) -> Result<()> {
    for item in &plan.items {
        match &item.action {
            RollbackAction::Restore(commit) => {
                let source = format!("--source={commit}");
                let args = ["restore", source.as_str(), "--worktree", "--", &item.path];
                if !git_ok(root, &args) {
                    bail!("falha ao restaurar {} de {commit}", item.path);
                }
            }
            RollbackAction::Remove => fs::remove_file(root.join(&item.path))?,
        }
    }
    Ok(())
}

/// Lista o rollback com a versão ou, com `--confirm` e a versão atual, desfaz os arquivos; o
/// rollback vazio não pede versão (RF-12, RF-13, CB-04, CB-05).
pub(crate) fn show_or_apply(
    root: &Path,
    plan: &Rollback,
    scope: &RollbackScope,
    request: &RollbackRequest,
) -> Result<()> {
    let count = plan.items.len();
    if count == 0 {
        println!("Nenhum arquivo {} com mudança sem commit.", scope.of);
        print_skipped(plan);
        return Ok(());
    }
    let version = version(root, plan)?;
    if !request.confirm {
        println!(
            "Rollback {}: {count} arquivo(s) com mudança sem commit.",
            scope.of
        );
        print(plan);
        println!("{}", version_line(&version));
        println!("Para aplicar: {} --confirm --version {version}", scope.show);
        return Ok(());
    }
    shown_version::require(&version, request.version, &scope.show)?;
    apply(root, plan)?;
    println!("Rollback aplicado {}: {count} arquivo(s).", scope.at);
    print(plan);
    Ok(())
}

/// `vostok task cancel <SPEC> <TASK...> --rollback [--confirm --version <hash>]`: lista ou aplica o
/// rollback das tarefas.
pub(crate) fn run(
    tasks: &Tasks,
    spec_id: &str,
    task_ids: &[String],
    request: &RollbackRequest,
) -> Result<()> {
    for task_id in task_ids {
        tasks.find_task(spec_id, task_id)?;
    }
    let root = tasks.project_root()?;
    let plan = plan(&tasks.harness, &root, spec_id, task_ids)?;
    show_or_apply(
        &root,
        &plan,
        &RollbackScope::tasks(spec_id, task_ids),
        request,
    )
}

/// Recusa o cancelamento quando uma tarefa iniciada de `files` deixou arquivos do Mudar sem commit.
pub(crate) fn refuse_dirty(tasks: &Tasks, spec_id: &str, files: &[PathBuf]) -> Result<()> {
    let status = &tasks.status;
    let started_statuses = [
        &status.in_progress,
        &status.executed,
        &status.validating,
        &status.awaiting_review,
        &status.blocked,
    ];
    let started: Vec<(String, String)> = files
        .iter()
        .map(|file| (task_id_of(file), status_of(file)))
        .filter(|(_, status)| started_statuses.contains(&status))
        .collect();
    let root = tasks.project_root()?;
    // Fora de um repositório git não há mudança sem commit a desfazer.
    if started.is_empty() || !git_ok(&root, &["rev-parse", "--is-inside-work-tree"]) {
        return Ok(());
    }
    let ids: Vec<String> = started.iter().map(|(id, _)| id.clone()).collect();
    if plan(&tasks.harness, &root, spec_id, &ids)?.is_empty() {
        return Ok(());
    }
    let listed: Vec<String> = started
        .iter()
        .map(|(id, status)| format!("{id} ({status})"))
        .collect();
    bail!(
        "as tarefas iniciadas têm arquivos do Mudar sem commit: {}. Veja o rollback com vostok task cancel {} --rollback, ou faça o commit, e cancele de novo; nada foi alterado",
        listed.join(", "),
        task_ref::joined(spec_id, &ids.join(" "), " ")
    )
}
