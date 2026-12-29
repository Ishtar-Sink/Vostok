//! Arquivos mudados pela tarefa: diferentes do commit base e ainda diferentes do HEAD, ou fora do git (SPEC-128).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::Value;

use crate::changes::{
    content_hash, git, harness_work, nul_records, repo, task_changes, task_state, ChangeAction,
    FileChange, Repo,
};
use crate::harness::Harness;

/// O relatório já pronto (não iniciada, sem base, congelada, não gravada) ou a tarefa em andamento a comparar.
pub(crate) enum TaskState {
    Ready(Value),
    Running(RunningTask),
}

/// Tarefa em andamento com commit base: o que a diff dela compara e o que deixa de fora.
pub(crate) struct RunningTask {
    pub(crate) folder: PathBuf,
    pub(crate) root: PathBuf,
    pub(crate) commit: String,
    pub(crate) dirty: Vec<(String, String)>,
    pub(crate) exclude: Vec<String>,
    pub(crate) own: Vec<String>,
    pub(crate) prefixes: Vec<String>,
}

impl RunningTask {
    /// Fora das pastas do harness, ou no "Mudar" da própria tarefa.
    fn keeps(&self, path: &str) -> bool {
        self.own.iter().any(|own| own == path)
            || !self
                .prefixes
                .iter()
                .any(|prefix| path.starts_with(prefix.as_str()))
    }

    /// Diff da tarefa com o patch de cada arquivo, sem as pastas do harness fora do "Mudar".
    pub(crate) fn changes(&self) -> Result<Vec<FileChange>> {
        let changes = task_changes(&self.root, &self.commit, &self.dirty, &self.exclude)?;
        Ok(changes
            .into_iter()
            .filter(|file| self.keeps(&file.path))
            .collect())
    }
}

/// Um caminho mudado desde a base, com o que aconteceu, se o git o rastreia e se já estava alterado.
pub(crate) struct Candidate {
    pub(crate) path: String,
    pub(crate) action: ChangeAction,
    pub(crate) tracked: bool,
    pub(crate) before: bool,
}

/// Raiz do projeto, `baseline_dirty` e caminhos das outras tarefas: o que a escolha deixa de fora.
pub(crate) struct TaskScope<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dirty: &'a [(String, String)],
    pub(crate) exclude: &'a [String],
}

/// Caminhos da tarefa sem o patch de cada arquivo, para a conferência de escopo; `None` sem commit base (RF-04).
pub(crate) fn changed_paths(
    harness: &Harness,
    spec: &str,
    task: &str,
) -> Result<Option<Vec<String>>> {
    let running = match task_state(harness, spec, task)? {
        TaskState::Ready(report) => return Ok(report_paths(&report)),
        TaskState::Running(running) => running,
    };
    let repo = repo(&running.root)?;
    let scope = TaskScope {
        root: &running.root,
        dirty: &running.dirty,
        exclude: &running.exclude,
    };
    let mut paths: Vec<String> = task_candidates(&repo, &running.commit, &scope)?
        .into_iter()
        .map(|candidate| candidate.path)
        .filter(|path| running.keeps(path))
        .collect();
    paths.sort();
    Ok(Some(paths))
}

/// Caminhos do relatório pronto; `None` quando ele não tem base.
fn report_paths(report: &Value) -> Option<Vec<String>> {
    if report["base"].is_null() {
        return None;
    }
    let files = report["files"].as_array().into_iter().flatten();
    Some(
        files
            .filter_map(|file| file["path"].as_str())
            .map(str::to_string)
            .collect(),
    )
}

/// Candidatos desde a base menos a pasta do harness, o "Mudar" das outras tarefas, o `baseline_dirty`
/// sem mudança e o rastreado igual ao HEAD (RF-01).
pub(crate) fn task_candidates(
    repo: &Repo,
    base: &str,
    scope: &TaskScope,
) -> Result<Vec<Candidate>> {
    let differing = head_paths(repo)?;
    let mut chosen = Vec::new();
    for (path, action, tracked) in candidates(repo, base)? {
        if harness_work(&path) || scope.exclude.contains(&path) {
            continue;
        }
        let before = match scope
            .dirty
            .iter()
            .find(|(dirty_path, _)| *dirty_path == path)
        {
            Some((_, hash)) if *hash == content_hash(scope.root, &path) => continue,
            Some(_) => true,
            None => false,
        };
        if tracked
            && differing
                .as_ref()
                .is_some_and(|paths| !paths.contains(&path))
        {
            continue;
        }
        chosen.push(Candidate {
            path,
            action,
            tracked,
            before,
        });
    }
    Ok(chosen)
}

/// Caminhos que diferem do HEAD, relativos à raiz; `None` sem HEAD, quando nada é igual a ele.
fn head_paths(repo: &Repo) -> Result<Option<HashSet<String>>> {
    let (code, _) = git(&repo.top, &["rev-parse", "--verify", "-q", "HEAD"])?;
    if code != 0 {
        return Ok(None);
    }
    let args = ["diff", "--name-only", "-z", "--no-renames", "HEAD", "--"];
    let (code, output) = git(&repo.top, &args)?;
    if code != 0 {
        bail!(
            "git diff --name-only HEAD falhou: {}",
            String::from_utf8_lossy(&output)
        );
    }
    Ok(Some(
        nul_records(&output)
            .filter_map(|path| repo.to_root(&path))
            .collect(),
    ))
}

/// Caminhos mudados desde a base, relativos à raiz: rastreados e fora do git.
fn candidates(repo: &Repo, base: &str) -> Result<Vec<(String, ChangeAction, bool)>> {
    let (code, output) = git(
        &repo.top,
        &["diff", "--name-status", "-z", "--no-renames", base, "--"],
    )?;
    if code != 0 {
        bail!(
            "git diff --name-status falhou: {}",
            String::from_utf8_lossy(&output)
        );
    }
    let mut paths = Vec::new();
    let mut records = nul_records(&output);
    while let (Some(status), Some(path)) = (records.next(), records.next()) {
        let action = match status.chars().next() {
            Some('A') => ChangeAction::Created,
            Some('D') => ChangeAction::Removed,
            _ => ChangeAction::Modified,
        };
        if let Some(path) = repo.to_root(&path) {
            paths.push((path, action, true));
        }
    }
    let (code, output) = git(
        &repo.top,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;
    if code != 0 {
        bail!("git ls-files falhou: {}", String::from_utf8_lossy(&output));
    }
    paths.extend(
        nul_records(&output)
            .filter_map(|path| repo.to_root(&path))
            .filter(|path| !crate::safe_write::is_temp_path(path))
            .map(|path| (path, ChangeAction::Created, false)),
    );
    Ok(paths)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;

    fn run_git(root: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    }

    #[test]
    fn rf05_sobra_fora_dos_arquivos_da_tarefa() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "a").unwrap();
        run_git(dir.path(), &["init", "-q"]);
        run_git(dir.path(), &["add", "a.txt"]);
        run_git(dir.path(), &["commit", "-qm", "a"]);
        fs::write(dir.path().join(".a.txt.1-0.tmp"), "sobra").unwrap();
        fs::write(dir.path().join("novo.txt"), "novo").unwrap();
        let found = candidates(&repo(dir.path()).unwrap(), "HEAD").unwrap();
        let names: Vec<&str> = found.iter().map(|(path, ..)| path.as_str()).collect();
        assert_eq!(names, ["novo.txt"]);
    }
}
