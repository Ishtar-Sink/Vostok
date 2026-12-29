//! Arquivos mudados fora de "Mudar": aviso no `check`, impedimento no `finish` e aceite com o motivo
//! do usuário (SPEC-111, RF-12 a RF-14).

use std::path::Path;

use anyhow::{bail, Result};

use crate::commands::autonomy::{gate_command, scope};
use crate::commands::manual_rounds;
use crate::commands::review::change_paths_of;
use crate::commands::task::{is_task_folder, TaskDoc, Tasks};
use crate::commands::task_detail::id_list;
use crate::commands::task_later;
use crate::harness::Harness;
use crate::support::config_get;

const ACCEPTED_KEY: &str = "accepted_paths";
const SINGLE_FILE: &str = "a tarefa está em arquivo único";
const NO_BASE: &str = "a tarefa não tem commit base gravado ou o projeto não usa git";
const UNWRITABLE: [char; 4] = [',', '[', ']', '\n'];

type Problem = (&'static str, String, String);

enum Checked {
    Paths(TaskPaths),
    Skipped(&'static str),
}

struct TaskPaths {
    changed: Vec<String>,
    listed: Vec<String>,
    accepted: Vec<String>,
}

impl TaskPaths {
    fn outside(&self) -> Vec<&str> {
        self.changed
            .iter()
            .map(String::as_str)
            .filter(|path| !gate_command::is_inside(path, &self.listed))
            .filter(|path| !self.accepted.iter().any(|accepted| accepted == path))
            .collect()
    }
}

fn normalized(path: &str) -> String {
    path.trim_start_matches("./")
        .trim_end_matches('/')
        .to_string()
}

/// Pastas de `persist_dir` das tarefas da spec: o `task persist` grava ali (RN-05).
fn evidence_dirs(tasks: &Tasks, spec: &str, names: &[String]) -> Vec<String> {
    let template =
        config_get(&tasks.harness.config_file("tasks.yml"), "persist_dir").unwrap_or_default();
    if template.trim().is_empty() {
        return Vec::new();
    }
    names
        .iter()
        .map(|name| normalized(&template.replace("<SPEC>", spec).replace("<TASK>", name)))
        .collect()
}

fn paths_of(tasks: &Tasks, spec: &str, task: &str, file: &Path) -> Result<Checked> {
    // Sem `estado.yml` a lista de caminhos da tarefa falha; o arquivo único só ganha o aviso.
    if !is_task_folder(file) {
        return Ok(Checked::Skipped(SINGLE_FILE));
    }
    let Some(paths) = crate::head_changes::changed_paths(&tasks.harness, spec, task)? else {
        return Ok(Checked::Skipped(NO_BASE));
    };
    let names = scope::tasks_of(&tasks.harness, spec);
    let evidence = evidence_dirs(tasks, spec, &names);
    let changed = paths
        .into_iter()
        .filter(|path| !gate_command::is_inside(path, &evidence))
        .collect();
    let listed = names
        .iter()
        .flat_map(|name| change_paths_of(&tasks.harness, spec, name).unwrap_or_default())
        .map(|path| normalized(&path))
        .collect();
    let accepted = id_list(file, ACCEPTED_KEY);
    Ok(Checked::Paths(TaskPaths {
        changed,
        listed,
        accepted,
    }))
}

fn warn_skipped(task: &str, reason: &str) {
    eprintln!(
        "Aviso: a conferência de arquivos fora de \"Mudar\" não foi feita em {task}: {reason}"
    );
}

/// O motivo de não conferir, quando a conferência não foi feita.
fn skipped_reason(checked: Result<Checked>) -> Option<String> {
    match checked {
        Ok(Checked::Paths(_)) => None,
        Ok(Checked::Skipped(reason)) => Some(reason.to_string()),
        Err(error) => Some(format!("{error:#}")),
    }
}

/// Roda a verificação e só depois avisa: ela pode criar arquivos, e o aviso precisa vê-los. Aprovada,
/// ela devolve para teste os casos manuais recusados ou bloqueados que a mudança corrigiu.
pub(crate) fn check(tasks: &Tasks, spec: &str, task: &str) -> Result<()> {
    let file = tasks.find_task(spec, task)?;
    tasks.require_running(&file, task)?;
    let verified = tasks.check(spec, task);
    let checked = paths_of(tasks, spec, task, &file);
    if let Ok(Checked::Paths(paths)) = &checked {
        for path in paths.outside() {
            eprintln!("Aviso: {task} mudou um arquivo fora de \"Mudar\": {path}");
        }
    }
    if let Some(reason) = skipped_reason(checked) {
        warn_skipped(task, &reason);
    }
    verified?;
    let returned = manual_rounds::return_after_fix(tasks, &file)?;
    manual_rounds::print_returned(&file, &returned);
    Ok(())
}

/// Impedimento do `finish` enquanto houver arquivo fora de "Mudar" sem aceite.
pub(crate) fn problem(
    tasks: &Tasks,
    spec: &str,
    task: &str,
    file: &Path,
) -> Result<Option<Problem>> {
    let Checked::Paths(paths) = paths_of(tasks, spec, task, file)? else {
        return Ok(None);
    };
    let outside = paths.outside();
    if outside.is_empty() {
        return Ok(None);
    }
    let mut detail = format!("{} fora de \"Mudar\", sem aceite", outside.len());
    for path in &outside {
        detail.push_str(&format!("\n   - {path}"));
    }
    let next = format!("vostok task accept-path {spec} {task} <CAMINHO> --motivo \"<palavras do usuário>\", ou o ajuste da tarefa");
    Ok(Some(("arquivos", detail, next)))
}

/// Conclui e, só depois, avisa quando a conferência não foi feita; a recusa não chega ao aviso.
pub(crate) fn finish(tasks: &Tasks, spec: &str, task: &str) -> Result<()> {
    tasks.finish(spec, task)?;
    task_later::show_at_end(tasks, spec);
    let checked = tasks
        .find_task(spec, task)
        .and_then(|file| paths_of(tasks, spec, task, &file));
    if let Some(reason) = skipped_reason(checked) {
        warn_skipped(task, &reason);
    }
    Ok(())
}

/// Aviso do espaço de build acima do limite; uma falha na medição nunca barra a conclusão.
pub(crate) fn build_space_block(harness: &Harness) -> Option<String> {
    use crate::commands::build::{human, measure, table};
    let measure = measure(harness).ok().filter(|m| m.over())?;
    Some(format!(
        "## Espaço de build\n\n{}\n\nTotal: {} de {}. Sugestão: vostok build clean --maiores\nPara não limpar automaticamente, peça uma regra do projeto (skill adjust-rules).",
        table(&measure),
        human(measure.total),
        measure.limit_text()
    ))
}

fn refuse_path(paths: &TaskPaths, spec: &str, task: &str, path: &str) -> Result<()> {
    if path.contains(UNWRITABLE) {
        bail!("{path} tem vírgula, colchete ou quebra de linha, que o aceite não grava; ponha o arquivo em \"Mudar\" com o ajuste da tarefa; nada foi gravado");
    }
    if gate_command::is_inside(path, &paths.listed) {
        bail!("{path} já está em \"Mudar\" de uma tarefa da {spec}; nada foi gravado");
    }
    if paths.accepted.iter().any(|accepted| accepted == path) {
        bail!("{path} já foi aceito em {task}; nada foi gravado");
    }
    if !paths.changed.iter().any(|changed| changed == path) {
        bail!("{path} não está entre os arquivos mudados por {task}; nada foi gravado");
    }
    Ok(())
}

/// Aceita um arquivo fora de "Mudar" só para esta tarefa e este caminho (RN-06).
pub(crate) fn accept(spec: &str, task: &str, path: &str, motivo: &str) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let file = tasks.find_task(spec, task)?;
    tasks.require_running(&file, task)?;
    let motivo = motivo.trim();
    let path = normalized(path);
    let checked = paths_of(&tasks, spec, task, &file)?;
    if motivo.is_empty() || motivo.contains('\n') {
        bail!("--motivo precisa das palavras do usuário, numa linha só; nada foi gravado");
    }
    let paths = match checked {
        Checked::Skipped(reason) => bail!("não há o que aceitar em {task}: {reason}"),
        Checked::Paths(paths) => paths,
    };
    refuse_path(&paths, spec, task, &path)?;
    tasks.append_record_row(
        &file,
        "aceite de arquivo",
        "aceito",
        &format!("{path}: {motivo}"),
    )?;
    let mut accepted = paths.accepted;
    accepted.push(path.clone());
    TaskDoc::at(&file).put(ACCEPTED_KEY, &format!("[{}]", accepted.join(", ")))?;
    println!("Arquivo aceito em {task}: {path}");
    println!(
        "Próximo: repetir vostok task check {spec} {task} ou vostok task finish {spec} {task}"
    );
    Ok(())
}
