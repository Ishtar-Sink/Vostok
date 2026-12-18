//! Cálculo da proposta de commits pelas tarefas concluídas: grupos por arquivo em comum, bloqueios por
//! tarefa aberta, arquivos de fora com o motivo e a versão (SPEC-111, RF-18).

use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Result};
use serde_json::Value;

use crate::changes;
use crate::commands::autonomy::{gate_command, scope};
use crate::commands::commit::Repo;
use crate::commands::review::change_paths_of;
use crate::commands::task::{is_task_folder, layout, status_of, TaskDoc, Tasks};
use crate::commands::task_detail::id_list;
use crate::harness::Harness;
use crate::support::sha256_hex;

const VERSION_LENGTH: usize = 12;
const CONCLUSION_STEP: &str = "conclusão";
const ACCEPTED_KEY: &str = "accepted_paths";
const NOT_FROZEN: &str = "nao_gravada";
const NO_DIFF: &str = "a tarefa não tem diff gravada na conclusão";
const NOTHING: &str = "nada foi proposto";
/// `AAAA-MM-DDTHH:MM:SSZ`.
const DATE_LENGTH: usize = 20;

/// Tarefas pedidas: as listadas, as de uma onda ou, sem nenhuma das duas, todas as concluídas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub tasks: Vec<String>,
    pub wave: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    pub path: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedCommit {
    pub tasks: Vec<String>,
    pub files: Vec<PlannedFile>,
}

/// Grupo que não entra na proposta: um dos arquivos também está mudado por uma tarefa aberta.
#[derive(Debug, Clone)]
pub struct Blocked {
    pub commit: PlannedCommit,
    pub file: String,
    pub open_task: String,
}

/// Tarefa ou arquivo pedido que ficou fora dos commits, com o motivo.
#[derive(Debug, Clone)]
pub struct LeftOut {
    pub what: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub commits: Vec<PlannedCommit>,
    pub blocked: Vec<Blocked>,
    pub left_out: Vec<LeftOut>,
    /// Arquivos mudados que não estão em nenhum grupo nem em `left_out`.
    pub unplaced: Vec<String>,
}

struct TaskInfo {
    id: String,
    file: PathBuf,
    status: String,
    wave: Option<u32>,
}

struct Context<'a> {
    harness: &'a Harness,
    spec: &'a str,
    selection: &'a Selection,
    tasks: Tasks,
    dirty: Vec<(String, String)>,
    repo: Repo,
}

/// Caminho para o git sem leitura de padrões: `a[1].txt` não casa com `a1.txt`.
pub fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

/// Os 12 primeiros caracteres do hash das linhas: os IDs de cada commit e um `caminho=hash` por arquivo.
pub fn version(commits: &[PlannedCommit]) -> String {
    let lines: Vec<String> = commits
        .iter()
        .flat_map(|commit| {
            let files = commit
                .files
                .iter()
                .map(|file| format!("{}={}", file.path, file.hash));
            std::iter::once(commit.tasks.join(",")).chain(files)
        })
        .collect();
    sha256_hex(lines.join("\n").as_bytes())[..VERSION_LENGTH].to_string()
}

fn task_infos(context: &Context, names: &[String]) -> Vec<TaskInfo> {
    let info = |name: &String| {
        let file = context.tasks.task_file(context.spec, name);
        let wave = TaskDoc::at(&file).get("wave").ok();
        TaskInfo {
            id: name.clone(),
            status: status_of(&file),
            wave: wave.and_then(|value| value.trim().parse().ok()),
            file,
        }
    };
    names.iter().map(info).collect()
}

/// IDs pedidos; recusa tarefa desconhecida, tarefa não concluída e onda vazia.
fn requested(context: &Context, infos: &[TaskInfo]) -> Result<Vec<String>> {
    let (spec, selection) = (context.spec, context.selection);
    if let Some(wave) = selection.wave {
        let ids: Vec<String> = infos
            .iter()
            .filter(|info| info.wave == Some(wave))
            .map(|info| info.id.clone())
            .collect();
        if ids.is_empty() {
            bail!("a onda {wave} não tem tarefa na {spec}; {NOTHING}");
        }
        return Ok(ids);
    }
    for id in &selection.tasks {
        let Some(info) = infos.iter().find(|info| &info.id == id) else {
            bail!("a tarefa {id} não existe na {spec}; {NOTHING}");
        };
        if info.status != context.tasks.status.done {
            bail!(
                "a {id} está em {}; só tarefa concluída entra na proposta; {NOTHING}",
                info.status
            );
        }
    }
    if selection.tasks.is_empty() {
        return Ok(infos.iter().map(|info| info.id.clone()).collect());
    }
    Ok(selection.tasks.clone())
}

fn report_paths(report: &Value) -> Vec<String> {
    report["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|change| change["path"].as_str())
        .map(str::to_string)
        .collect()
}

/// Data da última linha `conclusão` do registro: segunda coluna a data, terceira a etapa.
fn conclusion_time(record: &str) -> Option<String> {
    record.lines().rev().find_map(|line| {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let (date, step) = (*cells.get(2)?, *cells.get(3)?);
        let shaped = date.len() == DATE_LENGTH && date.ends_with('Z') && date.contains('T');
        (step == CONCLUSION_STEP && shaped).then(|| date.to_string())
    })
}

fn listed_paths(context: &Context, info: &TaskInfo) -> Result<Vec<String>> {
    let mut listed: Vec<String> = change_paths_of(context.harness, context.spec, &info.id)?
        .into_iter()
        .map(|path| path.trim_end_matches('/').to_string())
        .collect();
    listed.extend(id_list(&info.file, ACCEPTED_KEY));
    Ok(listed)
}

fn left(what: &str, reason: String) -> LeftOut {
    LeftOut {
        what: what.to_string(),
        reason,
    }
}

/// Separa os arquivos já commitados depois da conclusão da tarefa.
fn committed_after(
    context: &Context,
    id: &str,
    date: &str,
    inside: Vec<PlannedFile>,
) -> Result<(Vec<PlannedFile>, Vec<LeftOut>)> {
    let since = format!("--since={date}");
    let (mut files, mut out) = (Vec::new(), Vec::new());
    for file in inside {
        let path = literal(&file.path);
        let args = ["log", "-1", &since, "--format=%H", "--", &path];
        if !context.repo.query(&args)?.is_empty() {
            let reason = format!("já teve commit depois da conclusão da {id}");
            out.push(left(&file.path, reason));
        } else {
            files.push(file);
        }
    }
    Ok((files, out))
}

/// Arquivos da tarefa concluída que ainda estão mudados, e os que ficam fora com o motivo.
fn done_files(context: &Context, info: &TaskInfo) -> Result<(Vec<PlannedFile>, Vec<LeftOut>)> {
    let skipped = || (Vec::new(), vec![left(&info.id, NO_DIFF.to_string())]);
    // O arquivo único não tem `estado.yml`, e o `changes::report` falharia nele.
    if !is_task_folder(&info.file) {
        return Ok(skipped());
    }
    let report = changes::report(context.harness, context.spec, &info.id)?;
    if report["reason"].as_str() == Some(NOT_FROZEN) {
        return Ok(skipped());
    }
    let listed = listed_paths(context, info)?;
    let changed = report_paths(&report).into_iter().filter_map(|path| {
        let (_, hash) = context.dirty.iter().find(|(dirty, _)| *dirty == path)?;
        Some(PlannedFile {
            hash: hash.clone(),
            path,
        })
    });
    let (inside, outside): (Vec<_>, Vec<_>) =
        changed.partition(|file| gate_command::is_inside(&file.path, &listed));
    let reason = format!("mudado pela {} fora de \"Mudar\"", info.id);
    let mut out: Vec<LeftOut> = outside
        .iter()
        .map(|file| left(&file.path, reason.clone()))
        .collect();
    let record = fs::read_to_string(info.file.join(&layout().record)).unwrap_or_default();
    let Some(date) = conclusion_time(&record) else {
        return Ok((inside, out));
    };
    let (files, committed) = committed_after(context, &info.id, &date, inside)?;
    out.extend(committed);
    Ok((files, out))
}

fn open_files(context: &Context, info: &TaskInfo) -> Result<Vec<String>> {
    if !is_task_folder(&info.file) {
        return Ok(Vec::new());
    }
    let report = changes::report(context.harness, context.spec, &info.id)?;
    Ok(report_paths(&report))
}

/// Tarefas ligadas por arquivo em comum, mesmo por uma terceira, num só grupo; sem arquivo, fora.
fn groups(owned: &[(String, Vec<PlannedFile>)]) -> Vec<PlannedCommit> {
    let mut commits: Vec<PlannedCommit> = Vec::new();
    for (id, files) in owned.iter().filter(|(_, files)| !files.is_empty()) {
        let (linked, mut rest): (Vec<_>, Vec<_>) = commits
            .into_iter()
            .partition(|commit| commit.files.iter().any(|file| files.contains(file)));
        let mut merged = PlannedCommit {
            tasks: vec![id.clone()],
            files: files.clone(),
        };
        for commit in linked {
            merged.tasks.extend(commit.tasks);
            merged.files.extend(commit.files);
        }
        merged.tasks.sort();
        merged.files.sort_by(|a, b| a.path.cmp(&b.path));
        merged.files.dedup_by(|a, b| a.path == b.path);
        rest.push(merged);
        commits = rest;
    }
    commits.sort_by(|a, b| a.tasks.cmp(&b.tasks));
    commits
}

fn blocker(commit: &PlannedCommit, open: &[(String, Vec<String>)]) -> Option<Blocked> {
    commit.files.iter().find_map(|file| {
        let (task, _) = open.iter().find(|(_, paths)| paths.contains(&file.path))?;
        Some(Blocked {
            commit: commit.clone(),
            file: file.path.clone(),
            open_task: task.clone(),
        })
    })
}

#[derive(Default)]
struct Collected {
    owned: Vec<(String, Vec<PlannedFile>)>,
    open: Vec<(String, Vec<String>)>,
    left_out: Vec<LeftOut>,
}

fn collect(context: &Context, infos: &[TaskInfo], asked: &[String]) -> Result<Collected> {
    let (status, wave) = (&context.tasks.status, context.selection.wave.is_some());
    let mut collected = Collected::default();
    for info in infos {
        let is_asked = asked.contains(&info.id);
        if info.status == status.done {
            let (files, out) = done_files(context, info)?;
            collected.owned.push((info.id.clone(), files));
            collected
                .left_out
                .extend(out.into_iter().filter(|_| is_asked));
        } else if !status.closed(&info.status) {
            let paths = open_files(context, info)?;
            collected.open.push((info.id.clone(), paths));
            if wave && is_asked {
                let reason = format!("a tarefa ainda está em {}", info.status);
                collected.left_out.push(left(&info.id, reason));
            }
        }
    }
    Ok(collected)
}

pub fn plan(harness: &Harness, spec: &str, selection: &Selection) -> Result<Plan> {
    let names = scope::tasks_of(harness, spec);
    if names.is_empty() {
        bail!("a {spec} não tem tarefas; {NOTHING}");
    }
    let context = Context {
        harness,
        spec,
        selection,
        tasks: Tasks::new(harness.clone())?,
        dirty: changes::dirty_files(&harness.path("root")?)?,
        repo: Repo::open(harness)?,
    };
    let infos = task_infos(&context, &names);
    let asked = requested(&context, &infos)?;
    let collected = collect(&context, &infos, &asked)?;
    let (mut commits, mut blocked) = (Vec::new(), Vec::new());
    for commit in groups(&collected.owned) {
        if !commit.tasks.iter().any(|task| asked.contains(task)) {
            continue;
        }
        match blocker(&commit, &collected.open) {
            Some(block) => blocked.push(block),
            None => commits.push(commit),
        }
    }
    let placed = |path: &str| {
        let grouped = commits
            .iter()
            .chain(blocked.iter().map(|block| &block.commit));
        grouped
            .flat_map(|commit| &commit.files)
            .any(|file| file.path == path)
            || collected.left_out.iter().any(|out| out.what == path)
    };
    let unplaced = context
        .dirty
        .iter()
        .map(|(path, _)| path.clone())
        .filter(|path| !placed(path))
        .collect();
    Ok(Plan {
        commits,
        blocked,
        left_out: collected.left_out,
        unplaced,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(id: &str, paths: &[&str]) -> (String, Vec<PlannedFile>) {
        let file = |path: &&str| PlannedFile {
            path: path.to_string(),
            hash: format!("h{path}"),
        };
        (id.to_string(), paths.iter().map(file).collect())
    }

    fn commit(tasks: &[&str], paths: &[&str]) -> PlannedCommit {
        let (_, files) = owned("", paths);
        let tasks = tasks.iter().map(|id| id.to_string()).collect();
        PlannedCommit { tasks, files }
    }

    #[test]
    fn groups_join_tasks_linked_by_a_third_one() {
        let commits = groups(&[
            owned("TASK-01", &["a"]),
            owned("TASK-02", &["b"]),
            owned("TASK-03", &["a", "b"]),
            owned("TASK-04", &["c"]),
            owned("TASK-05", &[]),
        ]);
        let linked = commit(&["TASK-01", "TASK-02", "TASK-03"], &["a", "b"]);
        assert_eq!(commits, [linked, commit(&["TASK-04"], &["c"])]);
    }

    #[test]
    fn conclusion_time_is_the_last_conclusion_row() {
        let record = "| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\
            | 1 | 2026-01-02T00:00:00Z | conclusão | done | x |\n\
            | 2 | 2026-01-03T00:00:00Z | reabertura | in_progress | x |\n\
            | 3 | 2026-01-04T10:20:30Z | conclusão | done | x |\n\
            | 4 | 2026-01-05T00:00:00Z | pedido | liberado | x |\n";
        let last = conclusion_time(record);
        assert_eq!(last.as_deref(), Some("2026-01-04T10:20:30Z"));
        assert_eq!(
            conclusion_time("| 1 | ontem | conclusão | done | x |\n"),
            None
        );
    }
}
