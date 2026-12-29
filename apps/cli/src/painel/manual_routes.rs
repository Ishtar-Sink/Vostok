//! Rotas do caso manual: a leitura do estado, a remoção de anexo e o andamento salvo antes da decisão
//! (SPEC-135, RF-07, RF-10, CB-06, CB-11).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::post_guard::{trusted_request, write_guard, PostHeaders};
use super::questions::harness_of;
use super::review_post::known_ids;
use super::{json as json_reply, not_found, text, Painel, Reply, Session};
use crate::commands::evidence_marks::Marks;
use crate::commands::manual_panel::{self, CaseState};
use crate::commands::manual_progress::{Listed, Stage};
use crate::commands::manual_target::{open, require_open, Saved, Target, WriteError};
use crate::commands::task::Tasks;

pub(super) const FORBIDDEN: &str = "token ou origem recusados; nada foi gravado";

const REMOVE_BODY: &str =
    "corpo inválido; envie {\"etapa\": \"depois\", \"arquivo\": \"01-foto.png\"}; nada foi gravado";
const PROGRESS_BODY: &str =
    "corpo inválido; envie {\"marcas\": {...}, \"notas\": {...}}; nada foi gravado";

/// IDs da rota, já na forma esperada.
#[derive(Clone, Copy)]
pub(super) struct CaseIds<'a> {
    spec: &'a str,
    task: &'a str,
    evidence: &'a str,
}

impl<'a> CaseIds<'a> {
    pub(super) fn parse([spec, task, evidence]: [&'a str; 3]) -> Option<Self> {
        known_ids(spec, task, evidence).then_some(Self {
            spec,
            task,
            evidence,
        })
    }
}

/// Abre o caso como ele está agora no disco.
fn with_target<T>(
    painel: &Painel,
    ids: CaseIds,
    act: impl FnOnce(&Tasks, &Path) -> Result<T, WriteError>,
) -> Result<T, WriteError> {
    let tasks = Tasks::new(harness_of(painel))?;
    let file = tasks
        .find_task(ids.spec, ids.task)
        .map_err(|error| WriteError::NotFound(format!("{error:#}")))?;
    act(&tasks, &file)
}

/// Confere, sem trava, se o caso pode receber uma gravação e só então chama `act`.
pub(super) fn checked<T>(
    painel: &Painel,
    ids: CaseIds,
    act: impl FnOnce(&Target) -> Result<T, WriteError>,
) -> Result<T, WriteError> {
    with_target(painel, ids, |tasks, file| {
        require_open(tasks, file)?;
        let target = open(tasks, file, ids.evidence)?;
        target.require_undecided()?;
        act(&target)
    })
}

/// Grava com a trava das gravações, que só é solta com a resposta pronta: o hash dela é o do que foi
/// gravado.
pub(super) fn written(
    painel: &Painel,
    ids: CaseIds,
    change: impl FnOnce(&Target) -> Result<Saved, WriteError>,
) -> Reply {
    let _guard = write_guard();
    let result = checked(painel, ids, |target| {
        let saved = change(target)?;
        Ok((manual_panel::state(target)?, saved))
    });
    match result {
        Ok((state, saved)) => state_reply(painel, &state, &notices(&saved)),
        Err(error) => refusal(&error),
    }
}

fn notices(saved: &Saved) -> Vec<String> {
    let discarded = saved.discarded.map(str::to_string);
    let round = saved.round.map(|number| {
        format!("o caso mudou depois da última decisão; o teste anterior foi guardado na rodada {number}, com os anexos dele")
    });
    discarded.into_iter().chain(round).collect()
}

pub(super) fn refusal(error: &WriteError) -> Reply {
    let status = match error {
        WriteError::NotFound(_) => 404,
        WriteError::Conflict(_) | WriteError::Decided(_) => 409,
        WriteError::Invalid(_) => 400,
        WriteError::Other(_) => 500,
    };
    text(status, &error.to_string())
}

fn state_reply(painel: &Painel, state: &CaseState, notices: &[String]) -> Reply {
    let progress = &state.progress;
    let mut marks = Map::new();
    // O item nas duas listas fica com a marca do depois, que é a mais nova.
    for list in [&progress.before.marks, &progress.marks] {
        for item in list.items() {
            let mark = list.mark_of(item).map(|mark| mark.as_str());
            marks.insert(item.to_string(), mark.into());
        }
    }
    let listed = state.attachments.iter();
    let attachments: Vec<Value> = listed.map(|item| attachment(painel, item)).collect();
    let value = json!({
        "id": state.id,
        "arquivo": state.name,
        "sha256": state.sha256,
        "marcas": marks,
        "notas": progress.notes,
        "motivo_sem_antes": progress.before.missing_reason,
        "anexos": attachments,
        "avisos": notices,
    });
    json_reply(value.to_string())
}

fn attachment(painel: &Painel, item: &Listed) -> Value {
    let path = item.path.strip_prefix(&painel.project);
    json!({
        "etapa": item.attachment.stage.folder(),
        "arquivo": item.attachment.file,
        "origem": item.attachment.origin.as_str(),
        "antigo": item.legacy,
        "presente": item.path.is_file(),
        "caminho": path.unwrap_or(&item.path).to_string_lossy(),
    })
}

/// Etapa pelo nome que a tela usa, o mesmo da pasta.
pub(super) fn stage_of(text: &str) -> Option<Stage> {
    [Stage::Before, Stage::After]
        .into_iter()
        .find(|stage| stage.folder() == text)
}

pub(super) fn remove_post(
    painel: &Painel,
    session: &Session,
    ids: [&str; 3],
    headers: &PostHeaders,
    body: &[u8],
) -> Reply {
    if !trusted_request(session, headers) {
        return text(403, FORBIDDEN);
    }
    let Some(ids) = CaseIds::parse(ids) else {
        return not_found();
    };
    let Some((stage, file)) = removal(body) else {
        return text(400, REMOVE_BODY);
    };
    written(painel, ids, |target| {
        manual_panel::remove(target, stage, &file)
    })
}

fn removal(body: &[u8]) -> Option<(Stage, String)> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let stage = stage_of(value.get("etapa")?.as_str()?)?;
    let file = value.get("arquivo")?.as_str()?;
    Some((stage, file.to_string()))
}

pub(super) fn progress_post(
    painel: &Painel,
    session: &Session,
    ids: [&str; 3],
    headers: &PostHeaders,
    body: &[u8],
) -> Reply {
    if !trusted_request(session, headers) {
        return text(403, FORBIDDEN);
    }
    let Some(ids) = CaseIds::parse(ids) else {
        return not_found();
    };
    match progress(body) {
        Ok((marks, notes)) => written(painel, ids, |target| {
            manual_panel::save(target, &marks, &notes)
        }),
        Err(message) => text(400, &message),
    }
}

/// O envio traz o andamento inteiro: um campo ausente é erro, para não apagar o que estava salvo.
fn progress(body: &[u8]) -> Result<(Marks, BTreeMap<String, String>), String> {
    let value: Value = serde_json::from_slice(body).map_err(|_| PROGRESS_BODY)?;
    let marks = Marks::from_json(value.get("marcas").ok_or(PROGRESS_BODY)?)?;
    let notes = value
        .get("notas")
        .and_then(Value::as_object)
        .ok_or(PROGRESS_BODY)?;
    let note = |(item, note): (&String, &Value)| Some((item.clone(), note.as_str()?.to_string()));
    let notes: Option<BTreeMap<String, String>> = notes.iter().map(note).collect();
    Ok((marks.unwrap_or_default(), notes.ok_or(PROGRESS_BODY)?))
}

/// Responde o GET do andamento, também do caso decidido ou da tarefa fechada; `None` quando o caminho é
/// outro.
pub(super) fn route(painel: &Painel, parts: &[&str]) -> Option<Reply> {
    let ["api", "tarefas", spec, task, "evidencias", evidence, "andamento"] = parts else {
        return None;
    };
    let Some(ids) = CaseIds::parse([spec, task, evidence]) else {
        return Some(not_found());
    };
    let state = with_target(painel, ids, |tasks, file| {
        manual_panel::state(&open(tasks, file, ids.evidence)?)
    });
    Some(match state {
        Ok(state) => {
            let discarded: Vec<String> = state.discarded.map(str::to_string).into_iter().collect();
            state_reply(painel, &state, &discarded)
        }
        Err(error) => refusal(&error),
    })
}
