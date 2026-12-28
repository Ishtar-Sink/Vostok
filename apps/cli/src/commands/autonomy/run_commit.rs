//! O portão `approve-commit` do `vostok conduct run`: proposta, mensagens e um commit por vez (SPEC-112, RF-04).

use std::io::{ErrorKind, Write};
use std::process::{Command, Output, Stdio};

use anyhow::{bail, Context as _, Result};
use serde_json::Value;

use super::record::Target;
use super::run_foreign::{self, blocked_reasons, commits_of, items_of, text_of, Proposed};
use super::run_gates::{refused, target_text, Context, ERROR_PREFIX};
use super::run_out::{Finish, GateRun, Passed};
use super::run_record::{record, record_after_end, Decision};
use super::run_tail;
use crate::commands::commit::Repo;
use crate::commands::cycle::commit_message;
use crate::commands::cycle::commit_plan::Selection;
use crate::commands::cycle::outcome::StopKind;
use crate::commands::cycle::wave_advance::wave_of;
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::task::TaskDoc;

pub(super) const COMMIT_GATE: &str = "approve-commit";
const USER_CODE: u64 = 4;
const APPLY_REFUSED_STEP: &str = "resolver a recusa do git";
const BLOCKED_STEP: &str = "concluir a tarefa aberta";
const FOREIGN_STEP: &str = "mostrar o arquivo e a tarefa ao usuário e pedir a decisão dele";

/// O que commitar; `after_end` traz as tarefas que o aval terminado cobre.
pub(super) struct Batch {
    pub spec: String,
    pub selection: Selection,
    pub after_end: Option<Vec<String>>,
}

impl Batch {
    pub(super) fn of(spec: &str, selection: Selection) -> Self {
        Batch {
            spec: spec.to_string(),
            selection,
            after_end: None,
        }
    }
}

/// As palavras do portão depois da spec: a onda, a tarefa ou nada na avulsa.
pub(super) fn selection_of(spec: &str, words: &[String]) -> Option<Selection> {
    match words {
        [first, number] if first == "onda" => Some(Selection {
            wave: Some(number.parse().ok()?),
            ..Selection::default()
        }),
        [] if is_quick_id(spec) => Some(Selection::default()),
        [id] if id != "onda" => Some(match is_quick_id(spec) {
            true => Selection::default(),
            false => Selection {
                tasks: vec![id.clone()],
                wave: None,
            },
        }),
        _ => None,
    }
}

/// Roda o próprio binário na raiz do projeto, com a mensagem na entrada quando houver.
pub(super) fn child(context: &Context, args: &[&str], input: Option<&str>) -> Result<Output> {
    let exe = std::env::current_exe().context("não foi possível achar o executável do vostok")?;
    let root = &context.harness.root;
    let failed = || format!("não foi possível rodar vostok {}", args.join(" "));
    let stdin = match input {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    };
    let mut process = Command::new(exe)
        .args(args)
        .current_dir(root.parent().unwrap_or(root))
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(failed)?;
    if let (Some(text), Some(mut pipe)) = (input, process.stdin.take()) {
        // O filho que recusa sem ler a entrada fecha o pipe; o motivo dele vem no stderr.
        pipe.write_all(text.as_bytes())
            .or_else(|error| match error.kind() {
                ErrorKind::BrokenPipe => Ok(()),
                _ => Err(error),
            })
            .with_context(failed)?;
    }
    process.wait_with_output().with_context(failed)
}

/// As linhas de erro do filho numa só.
fn error_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| line.strip_prefix(ERROR_PREFIX).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("; ")
}

fn propose(context: &Context, spec: &str, selection: &Selection) -> Result<Value> {
    let wave = selection.wave.map(|wave| wave.to_string());
    let mut args = vec!["task", "commit", "propose", spec];
    args.extend(selection.tasks.iter().map(String::as_str));
    if let Some(wave) = &wave {
        args.extend(["--onda", wave]);
    }
    args.push("--json");
    let output = child(context, &args, None)?;
    let Ok(value) = serde_json::from_slice(&output.stdout) else {
        bail!("{}", error_of(&output));
    };
    Ok(value)
}

fn missing_messages(context: &Context, spec: &str, ids: &[String]) -> Result<Vec<String>> {
    let mut missing = Vec::new();
    for id in ids {
        let file = context.tasks.find_task(spec, id)?;
        if TaskDoc::at(&file).folder() && commit_message::load(&file)?.is_none() {
            missing.push(id.clone());
        }
    }
    Ok(missing)
}

fn message_command(spec: &str) -> String {
    match is_quick_id(spec) {
        true => format!("vostok task commit message {spec}"),
        false => format!("vostok task commit message {spec} <TASK>"),
    }
}

pub(super) fn missing_note(
    context: &Context,
    spec: &str,
    ids: &[String],
) -> Result<Option<String>> {
    let missing = missing_messages(context, spec, ids)?;
    if missing.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "sem mensagem de commit: {} (grave com {})",
        missing.join(", "),
        message_command(spec)
    )))
}

/// Soma a nota ao motivo da finalização; a falha ao ler as mensagens não a interrompe.
pub(super) fn add_missing_note(context: &Context, spec: &str, ids: &[String], reason: &mut String) {
    let note = match missing_note(context, spec, ids) {
        Ok(Some(note)) => note,
        Ok(None) => return,
        Err(error) => format!("{error:#}"),
    };
    reason.push_str(&format!("; {note}"));
}

fn stop(context: &Context, kind: StopKind, reason: String, step: &str) -> GateRun {
    GateRun::ended(context.stop(kind, reason, step))
}

/// A recusa da proposta antes de qualquer commit: aval que não cobre ou tarefa de antes dele.
fn rejected(context: &Context, batch: &Batch, proposal: &Value) -> Option<GateRun> {
    let Some(covered) = &batch.after_end else {
        if proposal["codigo"].as_u64() != Some(USER_CODE) {
            return None;
        }
        let reason = text_of(&proposal["parar"]);
        let step = text_of(&proposal["proximo"]);
        return Some(stop(context, StopKind::User, reason, &step));
    };
    let mut tasks = commits_of(proposal).into_iter().flat_map(|item| item.tasks);
    let id = tasks.find(|task| !covered.contains(task))?;
    let reason = format!("o commit reúne a {id}, concluída antes do aval");
    let step = "mostrar a proposta ao usuário e pedir a decisão dele";
    Some(stop(context, StopKind::User, reason, step))
}

/// A primeira tarefa de fora que está no arquivo único, sem onde guardar a mensagem.
fn single_file_left(context: &Context, spec: &str, left_out: &[String]) -> Option<String> {
    let ids = left_out.iter().filter_map(|item| item.split_once(": "));
    let single = |id: &&str| context.tasks.task_file(spec, id).is_file();
    ids.map(|(id, _)| id).find(single).map(str::to_string)
}

/// Sem commit a fazer: o motivo, salvo quando só há bloqueio.
fn nothing_to_commit(context: &Context, batch: &Batch, proposal: &Value) -> Option<GateRun> {
    let spec = &batch.spec;
    let left_out: Vec<String> = items_of(&proposal["fora"]).map(text_of).collect();
    if let Some(id) = single_file_left(context, spec, &left_out) {
        let wave = batch.selection.wave.map(|wave| format!(" --onda {wave}"));
        let step = format!(
            "vostok task commit propose {spec}{} e vostok task commit apply {spec} --commit <K> --versao <hash> < mensagem",
            wave.unwrap_or_default()
        );
        let reason =
            format!("a {id} está no arquivo único, sem mensagem de commit e fora da proposta");
        return Some(stop(context, StopKind::Agent, reason, &step));
    }
    if !blocked_reasons(proposal).is_empty() {
        return None;
    }
    let reason = format!(
        "nenhum commit a fazer; fora da proposta: {}",
        left_out.join("; ")
    );
    let step = "mostrar o motivo ao usuário";
    Some(stop(context, StopKind::User, reason, step))
}

fn without_messages(
    context: &Context,
    spec: &str,
    commits: &[Proposed],
) -> Result<Option<GateRun>> {
    let ids: Vec<String> = commits
        .iter()
        .flat_map(|commit| commit.tasks.clone())
        .collect();
    let Some(note) = missing_note(context, spec, &ids)? else {
        return Ok(None);
    };
    let step = format!("{} < mensagem", message_command(spec));
    Ok(Some(stop(context, StopKind::Agent, note, &step)))
}

pub(super) fn approve_commit(context: &Context, batch: &Batch) -> Result<GateRun> {
    let proposal = propose(context, &batch.spec, &batch.selection)?;
    if let Some(run) = rejected(context, batch, &proposal) {
        return Ok(run);
    }
    let (commits, foreign) = run_foreign::split(context, &batch.spec, commits_of(&proposal))?;
    if commits.is_empty() && foreign.is_empty() {
        if let Some(run) = nothing_to_commit(context, batch, &proposal) {
            return Ok(run);
        }
    }
    if let Some(run) = without_messages(context, &batch.spec, &commits)? {
        return Ok(run);
    }
    let version = text_of(&proposal["versao"]);
    let mut done = commit_all(context, batch, &commits, &version)?;
    let mut reasons = blocked_reasons(&proposal);
    let (kind, step) = match foreign.is_empty() {
        true => (StopKind::Agent, BLOCKED_STEP),
        false => (StopKind::User, FOREIGN_STEP),
    };
    reasons.extend(foreign);
    if done.finish.is_none() && !reasons.is_empty() {
        done.finish = Some(context.stop(kind, reasons.join("; "), step));
    }
    Ok(done)
}

/// Os commits livres, na ordem; o primeiro que falha encerra com o que já foi feito.
fn commit_all(
    context: &Context,
    batch: &Batch,
    commits: &[Proposed],
    version: &str,
) -> Result<GateRun> {
    let mut done = GateRun::default();
    for commit in commits {
        match commit_one(context, batch, commit, version)? {
            Ok(step) => done.steps.push(step),
            Err(finish) => {
                done.finish = Some(finish);
                break;
            }
        }
    }
    Ok(done)
}

/// Aval de tarefa e de avulsa não tem onda no título nem no alvo do passo.
fn wave_label(context: &Context, spec: &str, commit: &Proposed) -> Result<Option<u32>> {
    if matches!(context.target, Target::Task { .. }) || is_quick_id(spec) {
        return Ok(None);
    }
    let Some(first) = commit.tasks.first() else {
        return Ok(None);
    };
    wave_of(context.tasks, spec, first).map(Some)
}

fn recorded(
    context: &Context,
    batch: &Batch,
    commit: &Proposed,
    wave: Option<u32>,
) -> Result<(), Finish> {
    let title = match wave {
        Some(wave) => format!("Commit da onda {wave}"),
        None => "Commit".to_string(),
    };
    let decision = Decision {
        spec: &batch.spec,
        gate: COMMIT_GATE,
        title,
        ids: &commit.tasks,
    };
    let result = match batch.after_end {
        Some(_) => record_after_end(context, &decision),
        None => record(context, &decision),
    };
    let Err(error) = result else {
        return Ok(());
    };
    refused(context, &error).finish.map_or(Ok(()), Err)
}

fn message_of(context: &Context, spec: &str, ids: &[String]) -> Result<String> {
    let mut messages = Vec::new();
    for id in ids {
        let file = context.tasks.find_task(spec, id)?;
        messages.extend(commit_message::load(&file)?);
    }
    commit_message::combined(&messages).context("não há mensagem de commit gravada")
}

/// Um commit da proposta: decisão, mensagem e `apply`; o erro interno é a parada.
fn commit_one(
    context: &Context,
    batch: &Batch,
    commit: &Proposed,
    version: &str,
) -> Result<Result<Passed, Finish>> {
    let spec = &batch.spec;
    if batch.after_end.is_some() {
        if let Some(finish) = run_tail::withdrawn(context, spec)? {
            return Ok(Err(finish));
        }
    }
    let wave = wave_label(context, spec, commit)?;
    if let Err(finish) = recorded(context, batch, commit, wave) {
        return Ok(Err(finish));
    }
    let message = message_of(context, spec, &commit.tasks)?;
    let number = commit.number.to_string();
    let args = [
        "task", "commit", "apply", spec, "--commit", &number, "--versao", version,
    ];
    let output = child(context, &args, Some(&message))?;
    if !output.status.success() {
        let finish = context.stop(StopKind::User, error_of(&output), APPLY_REFUSED_STEP);
        return Ok(Err(finish));
    }
    let title = message.lines().next().unwrap_or_default();
    passed(context, spec, commit, (wave, title)).map(Ok)
}

fn passed(
    context: &Context,
    spec: &str,
    commit: &Proposed,
    (wave, title): (Option<u32>, &str),
) -> Result<Passed> {
    let hash = Repo::open(context.harness)?.query(&["rev-parse", "--short", "HEAD"])?;
    let hash = hash.trim().to_string();
    let target = match wave {
        Some(wave) => format!("{spec} onda {wave}"),
        None => target_text(context, spec),
    };
    Ok(Passed {
        gate: COMMIT_GATE,
        target,
        line: format!("Commit: {hash} {title} ({})", commit.tasks.join(", ")),
        result: hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_reads_wave_task_and_quick() {
        let read = |spec: &str, words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
            selection_of(spec, &words)
        };
        let task = |ids: &[&str], wave| {
            Some(Selection {
                tasks: ids.iter().map(|id| id.to_string()).collect(),
                wave,
            })
        };
        assert_eq!(read("SPEC-001", &["onda", "2"]), task(&[], Some(2)));
        assert_eq!(read("SPEC-001", &["TASK-03"]), task(&["TASK-03"], None));
        assert_eq!(read("QT-001", &[]), task(&[], None));
        assert_eq!(read("QT-001", &["QT-001"]), task(&[], None));
        for words in [&["onda"][..], &["onda", "x"], &[]] {
            assert_eq!(read("SPEC-001", words), None, "{words:?}");
        }
    }
}
