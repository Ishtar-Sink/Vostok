//! O que só a máquina aprovou e o usuário ainda não olhou, e a recusa que não reabriu a tarefa: a
//! regra única da lista, o comando, a decisão com a tarefa concluída e o aviso da finalização
//! (SPEC-110, RF-21, RF-23, RF-30; SPEC-134, RF-08).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::approved::ids_of;
use super::definition::{class_of, Class};
use super::standing::{is_from_user, Demand};
use crate::commands::autonomy::scope::{aval_owners, tasks_of};
use crate::commands::evidence_fields::{evidence_lines, must_items};
use crate::commands::project;
use crate::commands::quick::task_ref::{folder_of, is_quick_id, is_spec_id, joined};
use crate::commands::quick::PROMOTED_STATUS;
use crate::commands::review_file::{ReviewMark, ReviewRecord};
use crate::commands::task::{
    evidence_id, is_task_folder, status_of, EvidenceEntry, ReviewAction, ReviewError, ReviewOrigin,
    Tasks,
};

const TITLE_FIELD: &str = "Título";
const EMPTY: &str = "Nenhum print para olhar depois.";
const SHOW_FIRST: &str = "Mostre cada print ao usuário antes de gravar a resposta dele.";
const REJECT: &str = "Para recusar: vostok task evidence <SPEC_ID> <TASK_ID> --rejected <EV-NN> --motivo \"<motivo do usuário>\"";
const MARKS_OPTION: &str = " --marcas <1:ok,2:falhou,3:na>";
/// Tamanho de `AAAA-MM-DD` no começo da data da conferência.
const DAY_LENGTH: usize = 10;

/// Um print que só a máquina aprovou, ou recusado sem a tarefa concluída reabrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unseen {
    pub(crate) spec: String,
    pub(crate) task: String,
    pub(crate) evidence: String,
    pub(crate) title: String,
    pub(crate) file: String,
    pub(crate) date: String,
    pub(crate) task_status: String,
    /// Motivo da recusa que não reabriu a tarefa.
    pub(crate) refusal: Option<String>,
}

impl Unseen {
    /// IDs da tarefa como os comandos os recebem.
    fn task_ids(&self) -> String {
        joined(&self.spec, &self.task, " ")
    }

    fn line(&self) -> String {
        let day = self.date.get(..DAY_LENGTH).unwrap_or(&self.date);
        let ids = self.task_ids();
        let line = format!("{ids} {} {} ({day})", self.evidence, self.title);
        match &self.refusal {
            Some(reason) => {
                format!("{line} [recusado, tarefa não reaberta: {reason}; repita a recusa]")
            }
            None => line,
        }
    }

    fn json(&self) -> Value {
        let mut item = json!({
            "spec": self.spec,
            "tarefa": self.task,
            "evidencia": self.evidence,
            "titulo": self.title,
            "arquivo": self.file,
            "data": self.date,
            "status_tarefa": self.task_status,
        });
        if let Some(reason) = &self.refusal {
            item["recusa"] = json!(reason);
        }
        item
    }
}

fn is_machine_only(record: &ReviewRecord) -> bool {
    record.mark == ReviewMark::Accepted && record.origin == ReviewOrigin::Oraculo.as_str()
}

fn is_user_refusal(record: &ReviewRecord) -> bool {
    record.mark == ReviewMark::Rejected && is_from_user(record)
}

pub(crate) fn title_of(entry: &EvidenceEntry) -> String {
    let title = entry.fields.get(TITLE_FIELD).map(|text| text.trim());
    title
        .filter(|text| !text.is_empty())
        .unwrap_or(&entry.name)
        .to_string()
}

/// Os prints de uma tarefa que o usuário ainda precisa ver, na ordem de "Evidências".
pub(crate) fn unseen(tasks: &Tasks, folder: &Path) -> Result<Vec<Unseen>> {
    let status = status_of(folder);
    let gone = [tasks.status.cancelled.as_str(), PROMOTED_STATUS];
    if !is_task_folder(folder) || gone.contains(&status.as_str()) {
        return Ok(Vec::new());
    }
    let content = tasks.review_content(folder)?;
    let done = status == tasks.status.done;
    let mut reviews = tasks.reviews(folder, &content)?;
    reviews.retain(|record| is_machine_only(record) || (done && is_user_refusal(record)));
    if reviews.is_empty() {
        return Ok(Vec::new());
    }
    let kinds = tasks.evidence_kinds();
    let demand = Demand::of(tasks, folder)?;
    let (spec, task) = ids_of(folder);
    let mut found = Vec::new();
    for (index, entry) in tasks.evidence_entries(&content)?.iter().enumerate() {
        let record = reviews.iter().find(|record| record.name == entry.name);
        let Some(record) = record.filter(|_| class_of(entry, &kinds) == Class::Image) else {
            continue;
        };
        let refusal = is_user_refusal(record).then(|| record.text.clone());
        if refusal.is_some() && !demand.asks(entry) {
            continue;
        }
        found.push(Unseen {
            spec: spec.clone(),
            task: task.clone(),
            evidence: evidence_id(index),
            title: title_of(entry),
            file: entry.name.clone(),
            date: record.date.clone(),
            task_status: status.clone(),
            refusal,
        });
    }
    Ok(found)
}

/// Specs com tarefas e, no fim, as avulsas; com `only`, só a pedida, que precisa existir.
fn owners(tasks: &Tasks, only: Option<&str>) -> Result<Vec<String>> {
    let all = aval_owners(&tasks.harness);
    let Some(id) = only else {
        let (quick, specs): (Vec<_>, Vec<_>) = all.into_iter().partition(|id| is_quick_id(id));
        return Ok([specs, quick].concat());
    };
    if all.iter().any(|name| name == id) {
        return Ok(vec![id.to_string()]);
    }
    if !is_spec_id(id) || project::spec_files(&tasks.harness, id)?.is_empty() {
        bail!("'{id}' não existe entre as specs e as tarefas avulsas");
    }
    Ok(Vec::new())
}

/// As pastas ativas das tarefas, na ordem da lista.
pub(crate) fn folders(tasks: &Tasks, only: Option<&str>) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for spec in owners(tasks, only)? {
        let ids = tasks_of(&tasks.harness, &spec);
        found.extend(ids.iter().map(|id| folder_of(&tasks.tasks_root, &spec, id)));
    }
    Ok(found)
}

/// A lista das pastas ativas, por spec, tarefa e posição da evidência.
pub(crate) fn all(tasks: &Tasks, only: Option<&str>) -> Result<Vec<Unseen>> {
    let mut found = Vec::new();
    for folder in folders(tasks, only)? {
        found.extend(unseen(tasks, &folder)?);
    }
    Ok(found)
}

/// Além dos status de hoje, a tarefa concluída aceita aceitar ou recusar o que está na lista.
/// `decision` é `None` na geração, na retirada e na conferência autônoma.
pub(crate) fn require_open(
    tasks: &Tasks,
    file: &Path,
    task: &str,
    decision: Option<(ReviewAction, &[&str])>,
) -> Result<()> {
    let running = tasks.require_running(file, task);
    let Some((ReviewAction::Accept | ReviewAction::Reject, cited)) = decision else {
        return running;
    };
    if running.is_ok() || cited.is_empty() || status_of(file) != tasks.status.done {
        return running;
    }
    let listed = unseen(tasks, file)?;
    let is_listed = |given: &&str| {
        let same = |item: &Unseen| item.evidence == *given || item.file == *given;
        listed.iter().any(same)
    };
    if cited.iter().all(is_listed) {
        return Ok(());
    }
    running
}

/// A pasta da tarefa; a arquivada é recusada com o caminho que resta, a spec de correção.
pub(crate) fn find_or_archived(
    tasks: &Tasks,
    spec: &str,
    task: &str,
) -> Result<PathBuf, ReviewError> {
    let error = match tasks.find_task(spec, task) {
        Ok(file) => return Ok(file),
        Err(error) => error,
    };
    let known = is_quick_id(spec) || is_spec_id(spec);
    let archive = tasks.harness.path("archive").ok().filter(|_| known);
    let folder = archive.map(|dir| dir.join(spec).join("tasks").join(task));
    if folder.is_some_and(|folder| is_task_folder(&folder)) {
        return Err(ReviewError::Closed(format!(
            "a {spec} está arquivada; abra uma spec de correção com create-spec; nada foi registrado"
        )));
    }
    Err(ReviewError::TaskNotFound(error.to_string()))
}

/// Itens agrupados por tarefa, na ordem da lista.
fn by_task(items: &[Unseen]) -> impl Iterator<Item = &[Unseen]> {
    items.chunk_by(|a, b| (&a.spec, &a.task) == (&b.spec, &b.task))
}

/// Comandos de aceite de uma tarefa: um para os prints sem marcas e um para cada print com `Deve:`,
/// que pede as marcas do usuário.
fn accept_lines(tasks: &Tasks, items: &[Unseen]) -> Result<Vec<String>> {
    let Some(first) = items.first() else {
        return Ok(Vec::new());
    };
    let folder = folder_of(&tasks.tasks_root, &first.spec, &first.task);
    let section = tasks.subsection(&tasks.review_content(&folder)?, "evidence_subsection")?;
    let asks_marks = |item: &&Unseen| !must_items(&evidence_lines(&section, &item.file)).is_empty();
    let (marked, plain): (Vec<&Unseen>, Vec<&Unseen>) = items.iter().partition(asks_marks);
    let version = tasks.version_hint(&folder, &first.spec)?;
    let ids = first.task_ids();
    let line = |chosen: &[&Unseen], option: &str| {
        let reviewed: String = chosen
            .iter()
            .map(|item| format!(" --reviewed {}", item.evidence))
            .collect();
        format!("Para aceitar em {ids}: vostok task evidence {ids}{reviewed}{version}{option}")
    };
    let mut lines = Vec::new();
    if !plain.is_empty() {
        lines.push(line(&plain, ""));
    }
    lines.extend(marked.iter().map(|item| line(&[item], MARKS_OPTION)));
    Ok(lines)
}

/// O que vem depois dos itens: o total e os comandos que gravam a resposta do usuário.
fn footer(tasks: &Tasks, items: &[Unseen]) -> Result<Vec<String>> {
    let mut lines = vec![format!("Total: {}", items.len()), SHOW_FIRST.to_string()];
    for group in by_task(items) {
        lines.extend(accept_lines(tasks, group)?);
    }
    lines.push(REJECT.to_string());
    Ok(lines)
}

pub(crate) fn print(tasks: &Tasks, only: Option<&str>, json: bool) -> Result<()> {
    let items = all(tasks, only)?;
    if json {
        let listed: Vec<Value> = items.iter().map(Unseen::json).collect();
        let value = json!({ "total": items.len(), "itens": listed });
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    if items.is_empty() {
        println!("{EMPTY}");
        return Ok(());
    }
    for item in &items {
        println!("{}", item.line());
    }
    for line in footer(tasks, &items)? {
        println!("{line}");
    }
    Ok(())
}

fn grouped(items: &[&Unseen]) -> String {
    let groups: Vec<String> = items
        .chunk_by(|a, b| (&a.spec, &a.task) == (&b.spec, &b.task))
        .map(|group| {
            let ids: Vec<&str> = group.iter().map(|item| item.evidence.as_str()).collect();
            let task = group.first().map_or("", |item| item.task.as_str());
            format!("{task} ({})", ids.join(", "))
        })
        .collect();
    groups.join(", ")
}

fn unseen_warning(items: &[&Unseen], id: &str) -> Option<String> {
    let count = match items.len() {
        0 => return None,
        1 => "1 print aprovado só pela máquina ainda não foi olhado".to_string(),
        many => format!("{many} prints aprovados só pela máquina ainda não foram olhados"),
    };
    Some(format!(
        "Aviso: {count}: {}. Depois de arquivar, recusar um deles pede uma spec de correção. Veja com vostok task oracle list {id}.",
        grouped(items)
    ))
}

fn refusal_warning(items: &[&Unseen], id: &str) -> Option<String> {
    (!items.is_empty()).then(|| {
        format!(
            "Aviso: recusa gravada sem reabrir a tarefa: {}. Repita a recusa antes de arquivar. Veja com vostok task oracle list {id}.",
            grouped(items)
        )
    })
}

/// Aviso da finalização de uma spec ou avulsa; `None` sem nada a olhar.
pub(crate) fn warning(tasks: &Tasks, id: &str) -> Result<Option<String>> {
    let items = all(tasks, Some(id))?;
    let (refused, approved): (Vec<&Unseen>, Vec<&Unseen>) =
        items.iter().partition(|item| item.refusal.is_some());
    let warnings: Vec<String> = [unseen_warning(&approved, id), refusal_warning(&refused, id)]
        .into_iter()
        .flatten()
        .collect();
    Ok((!warnings.is_empty()).then(|| warnings.join("\n")))
}
