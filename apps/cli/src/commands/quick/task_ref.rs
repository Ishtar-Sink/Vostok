//! Resolução do ID da tarefa avulsa: reconhece o QT-NNN, expande a linha de comando e leva o par à
//! pasta (SPEC-108, RF-06, RF-21).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{anyhow, bail, Result};
use clap::{ArgMatches, CommandFactory};

use crate::commands::task::{is_task_folder, task_entries};
use crate::harness::Harness;
use crate::support::config_get;

pub const DEFAULT_PREFIX: &str = "QT";

/// Nomes do segundo posicional dos comandos que recebem a spec e a tarefa.
const TASK_POSITIONALS: [&str; 4] = ["task_id", "task", "task_ids", "tasks"];

const SUBTASK_POSITIONAL: &str = "subtask_id";

/// Prefixo de `quick_id` em `config/tasks.yml`, lido uma vez; o harness instalado antes da chave usa
/// o padrão.
pub fn quick_prefix() -> &'static str {
    static PREFIX: OnceLock<String> = OnceLock::new();
    PREFIX.get_or_init(|| {
        Harness::from_current_dir()
            .ok()
            .and_then(|harness| {
                config_get(&harness.config_file("tasks.yml"), "quick_id.prefix").ok()
            })
            .filter(|prefix| !prefix.is_empty())
            .unwrap_or_else(|| DEFAULT_PREFIX.to_string())
    })
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

pub fn is_quick_id(id: &str) -> bool {
    id.strip_prefix(quick_prefix())
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(is_number)
}

fn is_id_shaped(id: &str) -> bool {
    id.split_once('-').is_some_and(|(prefix, number)| {
        !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_uppercase()) && is_number(number)
    })
}

/// ID de evidência, que vem depois do ID da avulsa e não é outra tarefa.
fn is_evidence_id(id: &str) -> bool {
    id.strip_prefix("EV-").is_some_and(is_number)
}

/// ID de subtarefa, aceito depois do da avulsa só no comando que a recebe.
fn is_subtask_id(id: &str, command: &clap::Command) -> bool {
    let takes_subtask = || {
        let mut positionals = command.get_positionals();
        positionals.any(|arg| arg.get_id() == SUBTASK_POSITIONAL)
    };
    id.strip_prefix("SUB-").is_some_and(is_number) && takes_subtask()
}

pub(crate) fn is_spec_id(id: &str) -> bool {
    is_id_shaped(id) && !is_quick_id(id)
}

fn mixed(quick: &str, other: &str) -> anyhow::Error {
    anyhow!("a tarefa avulsa {quick} recebe só o ID dela, sem {other}")
}

/// `true` no par interno da avulsa (`QT-001 QT-001`), `false` no par de spec e tarefa.
pub(crate) fn check_pair(spec: &str, task: &str) -> Result<bool> {
    match (is_quick_id(spec), is_quick_id(task)) {
        (false, false) => Ok(false),
        (true, true) if spec == task => Ok(true),
        (true, _) => Err(mixed(spec, task)),
        (false, true) => Err(mixed(task, spec)),
    }
}

pub(crate) fn folder_of(tasks: &Path, spec: &str, task: &str) -> PathBuf {
    if is_quick_id(spec) {
        tasks.join(spec)
    } else {
        tasks.join(spec).join(task)
    }
}

pub(crate) fn checked_folder(tasks: &Path, spec: &str, task: &str) -> Result<PathBuf> {
    check_pair(spec, task)?;
    Ok(folder_of(tasks, spec, task))
}

fn single_file(tasks: &Path, spec: &str, task: &str) -> PathBuf {
    tasks.join(spec).join(format!("{task}.md"))
}

/// Pasta da tarefa ou, no formato antigo, o arquivo único dela.
pub(crate) fn task_path(tasks: &Path, spec: &str, task: &str) -> PathBuf {
    let folder = folder_of(tasks, spec, task);
    if is_task_folder(&folder) {
        folder
    } else {
        single_file(tasks, spec, task)
    }
}

/// Arquivo com a seção "Mudar": `execucao.md` na pasta ou o arquivo único.
pub(crate) fn execution_file(tasks: &Path, spec: &str, task: &str) -> Result<PathBuf> {
    let folder = checked_folder(tasks, spec, task)?;
    [folder.join("execucao.md"), single_file(tasks, spec, task)]
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| anyhow!("a tarefa {task} não foi encontrada: {}", folder.display()))
}

/// Spec e tarefas de um posicional único com todos os IDs, como no `vostok task reviews`.
pub(crate) fn split_ids(ids: &[String]) -> Result<(Option<String>, Vec<String>)> {
    let Some((first, rest)) = ids.split_first() else {
        return Ok((None, Vec::new()));
    };
    if is_quick_id(first) {
        for other in rest {
            check_pair(first, other)?;
        }
        return Ok((Some(first.clone()), vec![first.clone()]));
    }
    if is_spec_id(first) {
        return Ok((Some(first.clone()), rest.to_vec()));
    }
    Ok((None, ids.to_vec()))
}

/// Os dois IDs num texto; o par interno da avulsa sai com o ID uma vez só.
pub(crate) fn joined(first: &str, second: &str, separator: &str) -> String {
    if first == second && is_quick_id(first) {
        first.to_string()
    } else {
        format!("{first}{separator}{second}")
    }
}

pub(crate) fn is_quick_folder(file: &Path) -> bool {
    file.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(is_quick_id)
}

/// Tarefas da mesma spec; a avulsa só tem a si mesma.
pub(crate) fn siblings(file: &Path) -> Result<Vec<PathBuf>> {
    if is_quick_folder(file) {
        return Ok(vec![file.to_path_buf()]);
    }
    task_entries(file.parent().unwrap_or(Path::new("")))
}

/// Tarefas da spec da tarefa; `None` na avulsa, que não tem spec.
pub(crate) fn spec_siblings(file: &Path) -> Result<Option<Vec<PathBuf>>> {
    if is_quick_folder(file) {
        return Ok(None);
    }
    siblings(file).map(Some)
}

pub(crate) fn spec_of(file: &Path) -> String {
    let owner = if is_quick_folder(file) {
        Some(file)
    } else {
        file.parent()
    };
    owner
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Subcomando final da linha, com os nomes do caminho até ele.
fn leaf<'a>(
    root: &'a clap::Command,
    matches: &'a ArgMatches,
) -> (Vec<String>, &'a clap::Command, &'a ArgMatches) {
    let (mut path, mut command, mut current) = (Vec::new(), root, matches);
    while let Some((name, inner)) = current.subcommand() {
        let Some(found) = command.find_subcommand(name) else {
            break;
        };
        path.push(name.to_string());
        (command, current) = (found, inner);
    }
    (path, command, current)
}

fn first_raw(matches: &ArgMatches, id: &str) -> Option<String> {
    let mut values = matches.try_get_raw(id).ok().flatten()?;
    values.next()?.to_str().map(str::to_string)
}

fn quick_text(arg: &OsString) -> Option<String> {
    arg.to_str()
        .filter(|id| is_quick_id(id))
        .map(str::to_string)
}

fn refuse_spec(args: &[OsString], command: &clap::Command, matches: &ArgMatches) -> Result<()> {
    let typed = command
        .get_positionals()
        .filter_map(|arg| first_raw(matches, arg.get_id().as_str()))
        .find(|id| is_quick_id(id));
    // Num subcomando desconhecido, como `spec show`, a folha é o grupo, sem posicionais.
    let found = typed.or_else(|| {
        command
            .has_subcommands()
            .then(|| args.iter().find_map(quick_text))
            .flatten()
    });
    match found {
        Some(id) => {
            bail!("{id} é uma tarefa avulsa, não uma spec; use: vostok task load {id}")
        }
        None => Ok(()),
    }
}

fn expand_task(
    mut args: Vec<OsString>,
    command: &clap::Command,
    matches: &ArgMatches,
) -> Result<Vec<OsString>> {
    let mut positionals = command.get_positionals().map(|arg| arg.get_id().as_str());
    let (Some(owner), Some(task)) = (positionals.next(), positionals.next()) else {
        return Ok(args);
    };
    if !TASK_POSITIONALS.contains(&task) {
        return Ok(args);
    }
    let Some(quick) = first_raw(matches, owner).filter(|id| is_quick_id(id)) else {
        return Ok(args);
    };
    let own = |id: &str| is_evidence_id(id) || is_subtask_id(id, command);
    match first_raw(matches, task) {
        Some(next) if next == quick => return Ok(args),
        Some(next) if is_id_shaped(&next) && !own(&next) => return Err(mixed(&quick, &next)),
        _ => {}
    }
    if let Some(position) = args.iter().position(|arg| arg == quick.as_str()) {
        args.insert(position + 1, OsString::from(&quick));
    }
    Ok(args)
}

/// Troca o ID único da avulsa pelo par interno nos comandos de tarefa e o recusa nos de spec. A
/// linha sem um `QT-NNN` volta igual.
pub fn expand_args(args: Vec<OsString>) -> Result<Vec<OsString>> {
    if !args.iter().skip(1).any(|arg| quick_text(arg).is_some()) {
        return Ok(args);
    }
    let mut root = crate::cli::Cli::command().ignore_errors(true);
    root.build();
    let Ok(matches) = root.clone().try_get_matches_from(&args) else {
        return Ok(args);
    };
    let (path, command, current) = leaf(&root, &matches);
    match path.first().map(String::as_str) {
        Some("spec") => refuse_spec(&args, command, current).map(|()| args),
        Some("task") => expand_task(args, command, current),
        _ => Ok(args),
    }
}

pub fn expanded_args() -> Result<Vec<OsString>> {
    expand_args(std::env::args_os().collect())
}
