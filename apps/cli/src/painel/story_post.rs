//! POST do aceite e da recusa de uma história, pelas mesmas funções do `vostok story` e com a origem
//! `painel` (SPEC-115, RF-37 e RN-14).

use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};

use super::manual_routes::FORBIDDEN;
use super::post_guard::{trusted_request, write_guard, PostHeaders};
use super::{json_reply, not_found, read, safe_segment, stories, text, Painel, Reply, Session};
use crate::commands::story::content::Origin;
use crate::commands::story::decide::{accept, reject, Acceptance, DecideError, Refusal};
use crate::commands::story::state::Board;
use crate::commands::task::Tasks;
use crate::harness::Harness;

const ACCEPT_BODY: &str = "corpo inválido; envie {\"versao\": \"...\"}; nada foi gravado";
const REJECT_BODY: &str = "corpo inválido; envie {\"versao\": \"...\", \"motivo\": \"...\", \"tarefas\": [\"TASK-01\"]}; nada foi gravado";

enum Action {
    Accept,
    Reject,
}

/// O que a página enviou. Motivo e tarefas ausentes chegam vazios, e quem os recusa é a CLI.
struct Sent {
    version: String,
    reason: String,
    tasks: Vec<String>,
}

/// O que a decisão soma à história relida.
#[derive(Default)]
struct Outcome {
    released: Vec<String>,
    reopened: Vec<String>,
}

/// `target` é a spec, a história e a ação da rota; `sent`, os cabeçalhos e o corpo.
pub(super) fn decide_post(
    painel: &Painel,
    session: &Session,
    target: [&str; 3],
    sent: (&PostHeaders, &[u8]),
) -> Reply {
    let [spec, story, action] = target;
    let (headers, body) = sent;
    let (action, hint) = match action {
        "aceitar" => (Action::Accept, ACCEPT_BODY),
        "recusar" => (Action::Reject, REJECT_BODY),
        _ => return wrong_method(),
    };
    if !trusted_request(session, headers) {
        return text(403, FORBIDDEN);
    }
    if safe_segment(spec).is_err() || safe_segment(story).is_err() {
        return not_found();
    }
    let Some(sent) = parse(&action, body) else {
        return text(400, hint);
    };
    let _guard = write_guard();
    match decide(painel, (spec, story), &action, &sent) {
        Ok((tasks, outcome)) => {
            let status = read::spec_status(painel, spec).unwrap_or_default();
            match updated(&tasks, (spec, story)) {
                Ok(value) => json_reply(200, answer(value, &status, &outcome)),
                Err(error) => unread(&error),
            }
        }
        Err(error) => refusal(&error),
    }
}

/// `None` para o que não é o objeto do contrato; no aceite só a versão conta.
fn parse(action: &Action, body: &[u8]) -> Option<Sent> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let version = value.get("versao")?.as_str()?.trim().to_string();
    if version.is_empty() {
        return None;
    }
    let (reason, tasks) = match action {
        Action::Accept => (String::new(), Vec::new()),
        Action::Reject => (reason_of(&value)?, tasks_of(&value)?),
    };
    Some(Sent {
        version,
        reason,
        tasks,
    })
}

fn reason_of(value: &Value) -> Option<String> {
    match value.get("motivo") {
        None => Some(String::new()),
        Some(reason) => reason.as_str().map(str::to_string),
    }
}

fn tasks_of(value: &Value) -> Option<Vec<String>> {
    let Some(tasks) = value.get("tarefas") else {
        return Some(Vec::new());
    };
    let ids = tasks.as_array()?.iter();
    ids.map(|id| id.as_str().map(str::to_string)).collect()
}

fn decide(
    painel: &Painel,
    (spec_id, sto_id): (&str, &str),
    action: &Action,
    sent: &Sent,
) -> Result<(Tasks, Outcome), DecideError> {
    let root = painel.root.clone();
    let tasks = Tasks::new(Harness { root })?;
    let outcome = match action {
        Action::Accept => {
            let request = Acceptance {
                spec_id,
                sto_id,
                version: &sent.version,
                words: "",
                origin: Origin::Painel,
            };
            let released = accept(&tasks, &request)?.released;
            Outcome {
                released,
                ..Outcome::default()
            }
        }
        Action::Reject => {
            let request = Refusal {
                spec_id,
                sto_id,
                reason: &sent.reason,
                version: Some(&sent.version),
                tasks: &sent.tasks,
                origin: Origin::Painel,
            };
            let reopened = reject(&tasks, &request)?.reopened;
            Outcome {
                reopened,
                ..Outcome::default()
            }
        }
    };
    Ok((tasks, outcome))
}

fn refusal(error: &DecideError) -> Reply {
    let status = match error {
        DecideError::NotFound(_) => 404,
        DecideError::Invalid(_) => 400,
        DecideError::Conflict(_) => 409,
        DecideError::Failed(_) => 500,
    };
    text(status, &error.to_string())
}

/// A história relida do disco: o estado e a da vez mudam com a decisão.
fn updated(tasks: &Tasks, (spec_id, sto_id): (&str, &str)) -> Result<Map<String, Value>> {
    let board = Board::load(tasks, spec_id)?;
    let standing = board
        .find(sto_id)
        .ok_or_else(|| anyhow!("história {sto_id} não encontrada em {spec_id}"))?;
    stories::story_value(tasks, &board, standing)
}

fn answer(mut value: Map<String, Value>, spec_status: &str, outcome: &Outcome) -> Value {
    value.insert("spec_status".to_string(), json!(spec_status));
    value.insert("released".to_string(), json!(outcome.released));
    value.insert("reopened".to_string(), json!(outcome.reopened));
    Value::Object(value)
}

fn unread(error: &anyhow::Error) -> Reply {
    text(
        500,
        &format!("a decisão foi gravada, mas a história não pôde ser lida: {error:#}; recarregue a página"),
    )
}

/// As rotas de decisão só aceitam POST, e só nas duas ações.
pub(super) fn wrong_method() -> Reply {
    text(405, "método não permitido")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cb28_failed_reread_says_the_decision_was_saved() {
        let reply = unread(&anyhow!("sem acesso"));
        assert_eq!(reply.status, 500);
        let message = "a decisão foi gravada, mas a história não pôde ser lida: sem acesso; recarregue a página";
        assert_eq!(String::from_utf8(reply.body).unwrap(), message);
    }
}
