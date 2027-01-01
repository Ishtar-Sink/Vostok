//! Aceite e recusa da história, com as conferências que o chat e o painel compartilham (SPEC-115, RF-19
//! a RF-21 e RN-14).

use std::fs;
use std::path::Path;

use anyhow::anyhow;

use crate::commands::autonomy::store::{lock, Pending};
use crate::commands::guide::joined_or_dash;
use crate::commands::oracle::reopen::{reopen_locked, Reopening};
use crate::commands::oracle::reopen_notice::Before;
use crate::commands::quick::task_ref::folder_of;
use crate::commands::task::{layout, record_cells, status_of, utc_now, Tasks};

use super::closing::{self, Closing};
use super::content::{plain_words, Decision, DecisionResult, Origin};
use super::decide_scene::{refusal, Scene, NOTHING_SAVED};
use super::state::State;

pub(crate) use super::decide_scene::DecideError;

/// O aceite pedido, com a versão que o usuário viu.
pub(crate) struct Acceptance<'a> {
    pub(crate) spec_id: &'a str,
    pub(crate) sto_id: &'a str,
    pub(crate) version: &'a str,
    pub(crate) words: &'a str,
    pub(crate) origin: Origin,
}

pub(crate) struct Accepted {
    pub(crate) title: String,
    pub(crate) version: String,
    /// A história já estava aceita; nenhuma decisão foi gravada.
    pub(crate) repeated: bool,
    /// Quantos prints só a máquina aprovou.
    pub(crate) unseen: usize,
    /// Histórias que só esperavam por esta.
    pub(crate) released: Vec<String>,
    pub(crate) closing: Closing,
    /// O aceite que vale: o de agora ou o que já estava gravado.
    pub(crate) decision: Decision,
    /// Se a spec foi marcada como pronta agora.
    pub(crate) marked: bool,
}

/// A recusa pedida; o painel manda a versão que o usuário viu.
pub(crate) struct Refusal<'a> {
    pub(crate) spec_id: &'a str,
    pub(crate) sto_id: &'a str,
    pub(crate) reason: &'a str,
    pub(crate) version: Option<&'a str>,
    pub(crate) tasks: &'a [String],
    pub(crate) origin: Origin,
}

pub(crate) struct Rejected {
    pub(crate) title: String,
    // Lido só pelo servidor do painel, uma feature fora do padrão.
    #[cfg_attr(not(feature = "painel"), allow(dead_code))]
    pub(crate) reopened: Vec<String>,
    /// O que a reabertura mudou, uma linha por item.
    pub(crate) changes: Vec<String>,
}

/// Grava o aceite dado pelo usuário, se nada o impede e a versão é a que ele viu.
pub(crate) fn accept(tasks: &Tasks, request: &Acceptance) -> Result<Accepted, DecideError> {
    let _lock = lock(&tasks.harness)?;
    let scene = Scene::load(tasks, request.spec_id, request.sto_id)?;
    let words = plain_words(request.words);
    if words.is_empty() && request.origin == Origin::Chat {
        return Err(DecideError::invalid(
            "o aceite precisa das palavras do usuário em --pedido \"<palavras>\"",
        ));
    }
    let standing = scene.standing();
    if let (State::Accepted, Some(last)) = (standing.state, standing.record.decisions.last()) {
        return finished(tasks, &scene, last.clone(), true);
    }
    check_acceptable(&scene, request)?;
    let decision = Decision {
        result: DecisionResult::Accepted,
        at: utc_now(),
        version: scene.sheet.version.clone(),
        origin: request.origin.as_str().to_string(),
        words,
        tasks: Vec::new(),
    };
    let pending = standing.record.decided(&decision);
    crate::safe_write::write(&pending.path, &pending.updated)
        .map_err(|error| anyhow!(refusal(format!("{error:#}"))))?;
    finished(tasks, &scene, decision, false)
}

/// Com o aceite já no arquivo, marca a spec se nada mais falta.
fn finished(
    tasks: &Tasks,
    scene: &Scene,
    decision: Decision,
    repeated: bool,
) -> Result<Accepted, DecideError> {
    let (spec_id, record) = (&scene.board.spec_id, &scene.standing().record);
    let closing = closing::settle(tasks, spec_id).map_err(|error| {
        let id = &record.id;
        anyhow!("aceite de {spec_id}/{id} gravado, mas a spec não foi marcada: {error:#}; repita o mesmo comando para completar")
    })?;
    Ok(Accepted {
        title: record.title.clone(),
        version: decision.version.clone(),
        repeated,
        unseen: scene.sheet.unseen().len(),
        released: scene.released(),
        marked: matches!(closing, Closing::Implemented(_)) && !scene.spec_implemented,
        closing,
        decision,
    })
}

fn check_acceptable(scene: &Scene, request: &Acceptance) -> Result<(), DecideError> {
    let (spec_id, sto_id) = (request.spec_id, request.sto_id);
    let standing = scene.standing();
    if standing.state == State::Cancelled {
        return Err(DecideError::conflict(format!(
            "a {spec_id}/{sto_id} está cancelada; não há o que aceitar"
        )));
    }
    let blockers = scene.sheet.blockers(standing);
    if !blockers.is_empty() {
        let items: String = blockers.iter().map(|item| format!("- {item}\n")).collect();
        return Err(DecideError::Conflict(format!(
            "a {spec_id}/{sto_id} ainda não pode ser aceita:\n{items}{NOTHING_SAVED}"
        )));
    }
    if request.version != scene.sheet.version {
        let label = format!("{spec_id}/{sto_id}");
        return Err(old_version(&label, request.version));
    }
    Ok(())
}

fn old_version(label: &str, version: &str) -> DecideError {
    let ids = label.replace('/', " ");
    DecideError::conflict(format!(
        "a versão {version} não é a atual da {label}; mostre a história de novo ao usuário: vostok story show {ids}"
    ))
}

/// Grava a recusa e reabre as tarefas indicadas numa gravação só.
pub(crate) fn reject(tasks: &Tasks, request: &Refusal) -> Result<Rejected, DecideError> {
    let lock = lock(&tasks.harness)?;
    let (spec_id, sto_id) = (request.spec_id, request.sto_id);
    let scene = Scene::load(tasks, spec_id, sto_id)?;
    let reason = plain_words(request.reason);
    if reason.is_empty() {
        return Err(DecideError::invalid(
            "a recusa precisa do motivo em --reason \"<palavras do usuário>\"",
        ));
    }
    let ids = distinct(request.tasks);
    if ids.is_empty() {
        return Err(DecideError::invalid(
            "a recusa precisa das tarefas a reabrir em --tasks",
        ));
    }
    let record = &scene.standing().record;
    let left = left_to_reopen(tasks, spec_id, record.decisions.last(), (&reason, &ids));
    let (ids, story) = if left.is_empty() {
        let story = new_rejection(tasks, &scene, request, (&reason, &ids))?;
        (ids, story)
    } else {
        (left, record.unchanged())
    };
    let before = Before::of(tasks, spec_id, &ids)?;
    let reopening = Reopening {
        spec: spec_id,
        tasks: &ids,
        reason: &format!("{sto_id} recusada: {reason}"),
        story: Some(story),
    };
    reopen_locked(tasks, &lock, reopening, |_| Ok(()))?;
    Ok(Rejected {
        title: record.title.clone(),
        changes: before.changes(tasks)?,
        reopened: ids,
    })
}

/// O arquivo da história com a recusa, depois das conferências.
fn new_rejection(
    tasks: &Tasks,
    scene: &Scene,
    request: &Refusal,
    (reason, ids): (&str, &[String]),
) -> Result<Pending, DecideError> {
    let standing = scene.standing();
    let version = &scene.sheet.version;
    let label = format!("{}/{}", request.spec_id, request.sto_id);
    check_state(&label, standing.state, request.version, version)?;
    check_tasks(tasks, scene, ids)?;
    Ok(standing.record.decided(&Decision {
        result: DecisionResult::Rejected,
        at: utc_now(),
        version: version.clone(),
        origin: request.origin.as_str().to_string(),
        words: reason.to_string(),
        tasks: ids.to_vec(),
    }))
}

/// As tarefas que uma recusa igual, parada no meio da gravação, deixou de reabrir. A tarefa concluída
/// de novo depois da recusa não conta: ali o usuário está recusando a correção.
fn left_to_reopen(
    tasks: &Tasks,
    spec_id: &str,
    last: Option<&Decision>,
    (reason, ids): (&str, &[String]),
) -> Vec<String> {
    let same = |decision: &&Decision| {
        decision.result == DecisionResult::Rejected
            && decision.words == reason
            && decision.tasks == ids
    };
    let Some(decision) = last.filter(same) else {
        return Vec::new();
    };
    let done = &tasks.status.done;
    let left = ids.iter().filter(|id| {
        let folder = folder_of(&tasks.tasks_root, spec_id, id);
        let redone = last_done_at(&folder, done).is_some_and(|date| date > decision.at);
        status_of(&folder) == *done && !redone
    });
    left.cloned().collect()
}

/// Data da última conclusão no registro da tarefa.
fn last_done_at(folder: &Path, done: &str) -> Option<String> {
    let content = fs::read_to_string(folder.join(&layout().record)).ok()?;
    let rows = content.lines().rev().map(record_cells);
    let mut dates = rows.filter_map(|cells| match cells.as_slice() {
        [_, date, _, status, ..] if status == done => Some(date.clone()),
        _ => None,
    });
    dates.next()
}

/// Os IDs dados, sem vazio nem repetição, na mesma ordem.
fn distinct(given: &[String]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in given.iter().map(|id| id.trim()) {
        if !id.is_empty() && !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

/// O chat recusa a história pronta ou aceita. Com `shown`, do painel, só a pronta e na versão que o
/// usuário viu: o aceite não muda a versão, e ela sozinha não barraria uma segunda decisão.
fn check_state(
    label: &str,
    state: State,
    shown: Option<&str>,
    current: &str,
) -> Result<(), DecideError> {
    match (state, shown) {
        (State::Ready, Some(shown)) if shown != current => Err(old_version(label, shown)),
        (State::Accepted, Some(_)) => Err(DecideError::conflict(format!(
            "a {label} já foi aceita; para recusá-la, peça no chat"
        ))),
        (State::Ready | State::Accepted, _) => Ok(()),
        _ => Err(DecideError::conflict(format!(
            "a {label} está {}; só história pronta ou aceita é recusada",
            state.label()
        ))),
    }
}

/// Só tarefa concluída da própria história é reaberta; a mensagem lista todas as outras.
fn check_tasks(tasks: &Tasks, scene: &Scene, ids: &[String]) -> Result<(), DecideError> {
    let wrong: Vec<String> = ids
        .iter()
        .filter_map(|id| Some(format!("{id} ({})", why_not(tasks, scene, id)?)))
        .collect();
    if wrong.is_empty() {
        return Ok(());
    }
    let members = scene.standing().members.iter();
    let done = members.filter(|member| member.closed && !member.cancelled);
    let done: Vec<String> = done.map(|member| member.id.clone()).collect();
    let sto_id = &scene.standing().record.id;
    Err(DecideError::invalid(format!(
        "a recusa da {sto_id} não pode reabrir: {}; indique tarefas concluídas da {sto_id}: {}",
        wrong.join(", "),
        joined_or_dash(&done)
    )))
}

fn why_not(tasks: &Tasks, scene: &Scene, id: &str) -> Option<String> {
    let mut stories = scene.board.stories.iter();
    let found = stories.find_map(|story| {
        let member = story.members.iter().find(|member| member.id == id)?;
        Some((&story.record.id, member))
    });
    match found {
        Some((story, _)) if *story != scene.standing().record.id => Some(format!("de {story}")),
        Some((_, member)) if member.cancelled => Some("cancelada".to_string()),
        Some((_, member)) if !member.closed => Some(format!("{}, ainda aberta", member.status)),
        Some(_) => None,
        None if folder_of(&tasks.tasks_root, &scene.board.spec_id, id).exists() => {
            Some("sem história".to_string())
        }
        None => Some("não existe".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "SPEC-001/STO-01";

    fn conflict(result: Result<(), DecideError>) -> String {
        match result {
            Err(DecideError::Conflict(text)) => text,
            other => panic!("esperado conflito, veio {other:?}"),
        }
    }

    #[test]
    fn rn14_panel_refuses_what_the_chat_already_accepted() {
        let panel = check_state(LABEL, State::Accepted, Some("abc"), "abc");
        assert!(conflict(panel).contains("a SPEC-001/STO-01 já foi aceita; para recusá-la"));
        assert!(check_state(LABEL, State::Accepted, None, "abc").is_ok());
    }

    #[test]
    fn cb26_panel_needs_the_shown_version() {
        let old = check_state(LABEL, State::Ready, Some("old"), "abc");
        assert!(conflict(old).contains("a versão old não é a atual da SPEC-001/STO-01"));
        assert!(check_state(LABEL, State::Ready, Some("abc"), "abc").is_ok());
    }

    #[test]
    fn rf38_origin_names() {
        let names = [Origin::Chat, Origin::Painel].map(Origin::as_str);
        assert_eq!(names, ["chat", "painel"]);
    }
}
