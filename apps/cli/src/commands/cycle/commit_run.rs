//! `vostok task commit propose` e `apply`: guarda a proposta, monta a saída em texto e em JSON e faz
//! um commit dela, conferido pela versão (SPEC-111, RF-10, RF-18 e RF-19).

use std::fs;
use std::path::PathBuf;

use anyhow::{anyhow, Context as _, Result};
use serde_json::{json, Value};

use super::commit_plan::{self, Blocked, Plan, PlannedCommit, PlannedFile, Selection};
use super::outcome::{Exit, Outcome, StopKind, TaskResult};
use crate::commands::autonomy::record::Target;
use crate::commands::autonomy::{gate, scope};
use crate::commands::commit::{self, Repo};
use crate::commands::task::{status_of, Tasks};
use crate::commands::{project, quick::task_ref::is_quick_id};
use crate::harness::Harness;

const MAX_UNPLACED: usize = 20;
const UNPLACED: &str = "fora dos commits propostos";
const NOTHING_TO_DO: &str = "nenhum commit a fazer";
const WAITS_USER: &str = "a proposta espera o ok do usuário";
const NOT_COMMITTED: &str = "nada foi commitado";
const CHECK_NEXT: &str = "vostok commit check";
const PROPOSED: &str = "proposta";
const BLOCKED: &str = "bloqueada";

/// Pedido do `apply`: a seleção informada (vazia vale a guardada), o número do commit e a versão.
pub struct Request {
    pub selection: Selection,
    pub commit: usize,
    pub version: String,
}

/// Proposta guardada: a versão, a seleção e cada commit com a marca de aplicado.
struct Stored {
    version: Option<String>,
    selection: Selection,
    commits: Vec<(PlannedCommit, bool)>,
}

struct Proposal<'a> {
    harness: &'a Harness,
    spec: &'a str,
    selection: &'a Selection,
    plan: Plan,
    version: Option<String>,
}

fn proposal_file(harness: &Harness, spec: &str) -> Result<PathBuf> {
    Ok(harness.path("state")?.join(format!("commit-{spec}.json")))
}

fn save(harness: &Harness, spec: &str, stored: &Stored) -> Result<()> {
    let commit = |(commit, applied): &(PlannedCommit, bool)| {
        let files: Vec<Value> = commit
            .files
            .iter()
            .map(|file| json!({ "caminho": file.path, "hash": file.hash }))
            .collect();
        json!({ "tarefas": commit.tasks, "arquivos": files, "aplicado": applied })
    };
    let value = json!({
        "versao": stored.version,
        "tarefas": stored.selection.tasks,
        "onda": stored.selection.wave,
        "commits": stored.commits.iter().map(commit).collect::<Vec<_>>(),
    });
    let path = proposal_file(harness, spec)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .with_context(|| format!("não foi possível criar {}", dir.display()))?;
    }
    let text = format!("{}\n", serde_json::to_string_pretty(&value)?);
    fs::write(&path, text).with_context(|| format!("não foi possível gravar {}", path.display()))
}

fn strings(value: &Value) -> Option<Vec<String>> {
    let items = value.as_array()?.iter();
    items
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn stored_commit(value: &Value) -> Option<(PlannedCommit, bool)> {
    let file = |file: &Value| {
        Some(PlannedFile {
            path: file["caminho"].as_str()?.to_string(),
            hash: file["hash"].as_str()?.to_string(),
        })
    };
    let files = value["arquivos"]
        .as_array()?
        .iter()
        .map(file)
        .collect::<Option<_>>()?;
    let tasks = strings(&value["tarefas"])?;
    Some((PlannedCommit { tasks, files }, value["aplicado"].as_bool()?))
}

/// A proposta guardada; ausente ou ilegível dá `None`.
fn load(harness: &Harness, spec: &str) -> Option<Stored> {
    let text = fs::read_to_string(proposal_file(harness, spec).ok()?).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let wave = match &value["onda"] {
        Value::Null => None,
        number => Some(u32::try_from(number.as_u64()?).ok()?),
    };
    let commits = value["commits"].as_array()?.iter().map(stored_commit);
    Some(Stored {
        version: value["versao"].as_str().map(str::to_string),
        selection: Selection {
            tasks: strings(&value["tarefas"])?,
            wave,
        },
        commits: commits.collect::<Option<_>>()?,
    })
}

fn propose_command(spec: &str, selection: &Selection) -> String {
    let mut command = format!("vostok task commit propose {spec}");
    for task in selection.tasks.iter().filter(|task| *task != spec) {
        command.push_str(&format!(" {task}"));
    }
    if let Some(wave) = selection.wave {
        command.push_str(&format!(" --onda {wave}"));
    }
    command
}

fn apply_command(spec: &str, number: usize, version: &str) -> String {
    format!("vostok task commit apply {spec} --commit {number} --versao {version} < mensagem")
}

/// Todas as tarefas estão num aval de tarefa ativo ou sob um aval pai que alcança `done`.
fn covered(harness: &Harness, spec: &str, tasks: &[String]) -> Result<bool> {
    if !is_quick_id(spec) && project::spec_files(harness, spec)?.is_empty() {
        return Ok(false);
    }
    let avals = gate::task_avals(harness, spec)?;
    let done = Tasks::new(harness.clone())?.status.done;
    for task in tasks.iter().filter(|task| !avals.contains(task)) {
        let target = Target::Task {
            spec: spec.to_string(),
            task: task.clone(),
        };
        let Some(record) = scope::parent(harness, &target)? else {
            return Ok(false);
        };
        if scope::check_within(harness, &target, &done, &record).is_err() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn blocked_reason(block: &Blocked) -> String {
    format!(
        "{} também mudado pela {}, ainda aberta",
        block.file, block.open_task
    )
}

fn open_tasks(plan: &Plan) -> String {
    let mut open: Vec<&str> = plan
        .blocked
        .iter()
        .map(|block| block.open_task.as_str())
        .collect();
    open.sort();
    open.dedup();
    open.join(", ")
}

fn propose_outcome(proposal: &Proposal) -> Result<Outcome> {
    let Some(version) = proposal.version.as_deref() else {
        if proposal.plan.blocked.is_empty() {
            return Ok(Outcome::new(NOTHING_TO_DO));
        }
        let open = open_tasks(&proposal.plan);
        let again = propose_command(proposal.spec, proposal.selection);
        let next = format!("concluir a {open} e repetir {again}");
        let reason = format!("os commits esperam a {open}");
        return Ok(Outcome::new(next).stopped(StopKind::Agent, reason));
    };
    let apply = apply_command(proposal.spec, 1, version);
    let commits = &proposal.plan.commits;
    let tasks: Vec<String> = commits
        .iter()
        .flat_map(|commit| commit.tasks.clone())
        .collect();
    if covered(proposal.harness, proposal.spec, &tasks)? {
        return Ok(Outcome::new(apply));
    }
    let next = format!("mostrar a proposta ao usuário e, com o ok, {apply}");
    Ok(Outcome::new(next).stopped(StopKind::User, WAITS_USER))
}

fn task_results(proposal: &Proposal) -> Result<Vec<TaskResult>> {
    let tasks = Tasks::new(proposal.harness.clone())?;
    let result = |id: &String, result: &str, reason: Option<String>| TaskResult {
        id: id.clone(),
        status: status_of(&tasks.task_file(proposal.spec, id)),
        result: result.to_string(),
        reason,
        stop: None,
    };
    let commits = proposal
        .plan
        .commits
        .iter()
        .flat_map(|commit| &commit.tasks);
    let mut results: Vec<TaskResult> = commits.map(|id| result(id, PROPOSED, None)).collect();
    for block in &proposal.plan.blocked {
        let reason = || Some(blocked_reason(block));
        results.extend(
            block
                .commit
                .tasks
                .iter()
                .map(|id| result(id, BLOCKED, reason())),
        );
    }
    Ok(results)
}

/// Itens de fora: os motivos do cálculo e, depois, até 20 arquivos mudados sem grupo.
fn left_out(plan: &Plan) -> Vec<String> {
    let mut items: Vec<String> = plan
        .left_out
        .iter()
        .map(|out| format!("{}: {}", out.what, out.reason))
        .collect();
    let shown = plan.unplaced.iter().take(MAX_UNPLACED);
    items.extend(shown.map(|path| format!("{path}: {UNPLACED}")));
    let rest = plan.unplaced.len().saturating_sub(MAX_UNPLACED);
    if rest > 0 {
        items.push(format!("e mais {rest} arquivo(s) {UNPLACED}"));
    }
    items
}

fn plan_lines(proposal: &Proposal) -> Vec<String> {
    let mut lines = vec![match &proposal.version {
        Some(version) => format!("Versão: {version}"),
        None => format!("Nada a propor na {}.", proposal.spec),
    }];
    for (index, commit) in proposal.plan.commits.iter().enumerate() {
        lines.push(format!("Commit {}: {}", index + 1, commit.tasks.join(", ")));
        lines.extend(commit.files.iter().map(|file| format!("- {}", file.path)));
    }
    for block in &proposal.plan.blocked {
        let tasks = block.commit.tasks.join(", ");
        lines.push(format!("Bloqueado: {tasks}: {}", blocked_reason(block)));
    }
    let items = left_out(&proposal.plan);
    if !items.is_empty() {
        lines.push("Fora da proposta:".to_string());
        lines.extend(items.iter().map(|item| format!("- {item}")));
    }
    lines
}

fn commits_json(commits: &[PlannedCommit]) -> Vec<Value> {
    let commit = |(index, commit): (usize, &PlannedCommit)| {
        let paths: Vec<&str> = commit.files.iter().map(|file| file.path.as_str()).collect();
        json!({ "numero": index + 1, "tarefas": commit.tasks, "arquivos": paths })
    };
    commits.iter().enumerate().map(commit).collect()
}

/// Imprime o texto ou um JSON só, com os campos do comando, e sai com o código do `Outcome`.
fn emit(outcome: &Outcome, lines: &[String], extra: Value, json: bool) -> Result<()> {
    if !json {
        lines.iter().for_each(|line| println!("{line}"));
        return outcome.finish(false);
    }
    let mut value = outcome.json();
    if let (Some(target), Value::Object(fields)) = (value.as_object_mut(), extra) {
        target.extend(fields);
    }
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}

pub fn propose(spec: &str, selection: &Selection, json: bool) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let plan = commit_plan::plan(&harness, spec, selection)?;
    let version = (!plan.commits.is_empty()).then(|| commit_plan::version(&plan.commits));
    let commits = plan.commits.iter().map(|commit| (commit.clone(), false));
    let stored = Stored {
        version: version.clone(),
        selection: selection.clone(),
        commits: commits.collect(),
    };
    save(&harness, spec, &stored)?;
    let proposal = Proposal {
        harness: &harness,
        spec,
        selection,
        plan,
        version,
    };
    let outcome = propose_outcome(&proposal)?.with_tasks(task_results(&proposal)?);
    let extra = json!({
        "versao": proposal.version,
        "commits": commits_json(&proposal.plan.commits),
        "fora": left_out(&proposal.plan),
    });
    emit(&outcome, &plan_lines(&proposal), extra, json)
}

/// Confere o pedido contra a proposta guardada e o cálculo de agora, antes de ler a mensagem.
fn checked(harness: &Harness, spec: &str, request: &Request) -> Result<Stored> {
    let refuse = |text: String| anyhow!("{text}; {NOT_COMMITTED}");
    let Some(stored) = load(harness, spec) else {
        let again = propose_command(spec, &Selection::default());
        return Err(refuse(format!(
            "não há proposta guardada da {spec}; rode {again}"
        )));
    };
    let again = propose_command(spec, &stored.selection);
    let (asked, number) = (&request.version, request.commit);
    if stored.version.as_deref() != Some(asked.as_str()) {
        let text = format!("a versão {asked} não é a da proposta guardada; rode {again}");
        return Err(refuse(text));
    }
    let given = &request.selection;
    if (!given.tasks.is_empty() || given.wave.is_some()) && *given != stored.selection {
        let text = format!("as tarefas ou a onda pedidas não são as da proposta {asked}");
        return Err(refuse(text));
    }
    let Some((_, applied)) = number
        .checked_sub(1)
        .and_then(|index| stored.commits.get(index))
    else {
        return Err(refuse(format!(
            "a proposta {asked} não tem o commit {number}"
        )));
    };
    if *applied {
        let text = format!("o commit {number} da proposta {asked} já foi aplicado");
        return Err(refuse(text));
    }
    let stale = || {
        let text =
            format!("os arquivos ou as tarefas mudaram desde a proposta {asked}; rode {again}");
        refuse(text)
    };
    let fresh = commit_plan::plan(harness, spec, &stored.selection).map_err(|_| stale())?;
    let open = stored.commits.iter().filter(|(_, applied)| !applied);
    if open
        .clone()
        .any(|(commit, _)| !fresh.commits.contains(commit))
    {
        return Err(stale());
    }
    Ok(stored)
}

/// Faz o commit só com os arquivos guardados; o caminho já tirado do stage por `git rm` volta ao
/// stage antes, porque o `git add` não o acha mais.
fn commit_files(harness: &Harness, files: &[PlannedFile]) -> Result<String> {
    let repo = Repo::open(harness)?;
    repo.require_reference()?;
    let root = harness.path("root")?;
    let paths: Vec<String> = files
        .iter()
        .map(|file| commit_plan::literal(&file.path))
        .collect();
    for (file, path) in files.iter().zip(&paths) {
        if fs::symlink_metadata(root.join(&file.path)).is_err() {
            repo.query(&["reset", "-q", "--", path])?;
        }
    }
    commit::commit(&repo, &paths, &[])
}

pub fn apply(spec: &str, request: &Request, json: bool) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let mut stored = checked(&harness, spec, request)?;
    let index = request.commit - 1;
    let summary = commit_files(&harness, &stored.commits[index].0.files)?;
    stored.commits[index].1 = true;
    save(&harness, spec, &stored)?;
    let version = request.version.as_str();
    let next = stored
        .commits
        .iter()
        .position(|(_, applied)| !applied)
        .map(|open| apply_command(spec, open + 1, version))
        .unwrap_or_else(|| CHECK_NEXT.to_string());
    let extra = json!({ "versao": version, "commit": request.commit, "resumo": summary });
    emit(
        &Outcome::new(next),
        std::slice::from_ref(&summary),
        extra,
        json,
    )
}

/// Tarefas do commit guardado, para o portão do aval; vazia quando a versão ou o número não batem.
pub fn requested_tasks(harness: &Harness, spec: &str, commit: usize, version: &str) -> Vec<String> {
    let Some(stored) = load(harness, spec) else {
        return Vec::new();
    };
    if stored.version.as_deref() != Some(version) {
        return Vec::new();
    }
    let found = commit
        .checked_sub(1)
        .and_then(|index| stored.commits.get(index));
    found
        .map(|(commit, _)| commit.tasks.clone())
        .unwrap_or_default()
}
