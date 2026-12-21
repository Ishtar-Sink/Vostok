//! Perguntas de um escopo no painel: a leitura e a resposta, gravada pela mesma função do
//! `vostok question answer` (SPEC-105, DEC-008).

use std::path::Path;

use serde_json::{json, Map, Value};

use super::post_guard::{trusted_request, write_guard, PostHeaders};
use super::{json as json_reply, not_found, text, Painel, Reply, Session};
use crate::commands::decision_answer::ensure_scope;
use crate::commands::project::is_project_id;
use crate::commands::question::answer::{self, AnswerError, AnswerRequest, Pick};
use crate::commands::question::inherited;
use crate::commands::question::state::{self, Status};
use crate::commands::question::store::{self, is_question_id, Question, QuestionFile};
use crate::commands::spec::decisions_file;
use crate::commands::task::is_spec_id;
use crate::harness::Harness;

const ORIGIN: &str = "painel";

const INVALID_BODY: &str =
    "corpo inválido; envie {\"opcao\": \"A\", \"comentario\": \"...\", \"sha256\": \"...\"}, \
com \"recomendada\": true ou \"outro\": \"...\" no lugar de opcao; nada foi gravado";

const MISSING_SHA256: &str =
    "falta o sha256 da pergunta lida; recarregue e envie de novo; nada foi gravado";

/// Uma pergunta como a tela a recebe, com o escopo e o hash do arquivo em que ela mora.
struct View<'a> {
    id: &'a str,
    scope: &'a str,
    sha256: &'a str,
    question: &'a Question,
    status: &'a Status,
}

impl View<'_> {
    fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), self.id.into());
        map.insert("escopo".into(), self.scope.into());
        map.insert("sha256".into(), self.sha256.into());
        map.insert("rodada".into(), self.question.round.into());
        map.insert("estado".into(), self.status.state.key().into());
        map.insert("motivo".into(), self.status.reason.as_str().into());
        if let Value::Object(fields) = self.question.draft.to_value() {
            map.extend(fields);
        }
        let mut replies: Vec<Value> = self.question.replies.iter().map(|r| r.to_value()).collect();
        map.insert("vigente".into(), replies.pop().unwrap_or(Value::Null));
        map.insert("historico".into(), Value::Array(replies));
        Value::Object(map)
    }
}

/// Responde `GET /api/perguntas/<ESCOPO>`; `None` quando o caminho é outro.
pub(super) fn route(painel: &Painel, parts: &[&str]) -> Option<Reply> {
    match parts {
        ["api", "perguntas"] => Some(super::questions_index::reading(painel)),
        ["api", "perguntas", scope] => Some(reading(painel, scope)),
        _ => None,
    }
}

fn reading(painel: &Painel, scope: &str) -> Reply {
    if !is_spec_id(scope) {
        return not_found();
    }
    let harness = harness_of(painel);
    if let Err(error) = ensure_scope(&harness, scope) {
        return text(404, &format!("{error:#}"));
    }
    match document(&harness, scope) {
        Ok(document) => json_reply(document.to_string()),
        Err(error) => text(500, &format!("{error:#}")),
    }
}

/// Responde `POST /api/perguntas/<ESCOPO>/<ID>/responder`; `target` são os segmentos entre
/// `perguntas` e `responder`, com o projeto no meio quando a pergunta é herdada.
pub(super) fn answer_post(
    painel: &Painel,
    session: &Session,
    target: &[&str],
    headers: &PostHeaders,
    body: &[u8],
) -> Reply {
    let (scope, project, question) = match target {
        [scope, question] => (*scope, None, *question),
        [scope, project, question] => (*scope, Some(*project), *question),
        _ => return text(405, "método não permitido"),
    };
    if !trusted_request(session, headers) {
        return text(403, "token ou origem recusados; nada foi gravado");
    }
    if !is_spec_id(scope) || !project.is_none_or(is_project_id) || !is_question_id(question) {
        return not_found();
    }
    let body = match AnswerBody::parse(body) {
        Ok(body) => body,
        Err(message) => return text(400, message),
    };
    let id = match project {
        Some(project) => format!("{project}/{question}"),
        None => question.to_string(),
    };
    let request = AnswerRequest {
        scope,
        id: &id,
        pick: body.pick(),
        comment: &body.comment,
        origin: ORIGIN,
        expected_sha256: Some(&body.sha256),
    };
    let _guard = write_guard();
    match answer::record(&harness_of(painel), &request) {
        Ok(_) => reading(painel, scope),
        Err(error) => answer_error(error),
    }
}

/// Traduz a recusa para o código HTTP; em `Other`, parte da gravação pode ter acontecido.
fn answer_error(error: AnswerError) -> Reply {
    let status = match &error {
        AnswerError::NotFound(_) => 404,
        AnswerError::Changed(_) => 409,
        AnswerError::Refused(_) => 400,
        AnswerError::Other(_) => return text(500, &error.to_string()),
    };
    text(status, &format!("{error}; nada foi gravado"))
}

enum Choice {
    Option(String),
    Recommended,
    Other(String),
}

/// Corpo do POST de resposta: uma só escolha, o comentário e o hash da pergunta lida.
struct AnswerBody {
    choice: Choice,
    comment: String,
    sha256: String,
}

impl AnswerBody {
    /// Erro com a mensagem da resposta 400.
    fn parse(body: &[u8]) -> Result<Self, &'static str> {
        let value: Value = serde_json::from_slice(body).map_err(|_| INVALID_BODY)?;
        let object = value.as_object().ok_or(INVALID_BODY)?;
        let field = |name: &str| match object.get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(INVALID_BODY),
        };
        let recommended = match object.get("recomendada") {
            None => false,
            Some(Value::Bool(chosen)) => *chosen,
            Some(_) => return Err(INVALID_BODY),
        };
        let choice = match (field("opcao")?, recommended, field("outro")?) {
            (Some(option), false, None) => Choice::Option(option),
            (None, true, None) => Choice::Recommended,
            (None, false, Some(other)) => Choice::Other(other),
            _ => return Err(INVALID_BODY),
        };
        Ok(Self {
            choice,
            comment: field("comentario")?.unwrap_or_default(),
            sha256: field("sha256")?.ok_or(MISSING_SHA256)?,
        })
    }

    fn pick(&self) -> Pick<'_> {
        match &self.choice {
            Choice::Option(option) => Pick::Option(option),
            Choice::Recommended => Pick::Recommended,
            Choice::Other(other) => Pick::Other(other),
        }
    }
}

pub(super) fn harness_of(painel: &Painel) -> Harness {
    Harness {
        root: painel.root.clone(),
    }
}

fn document(harness: &Harness, scope: &str) -> anyhow::Result<Value> {
    let file = QuestionFile::load(harness, scope)?;
    let statuses = state::statuses(&file.questions);
    let pending = state::pending_ids(&file.questions, &statuses);
    let own: Vec<Value> = file
        .questions
        .iter()
        .zip(&statuses)
        .map(|(question, status)| {
            View {
                id: &question.id,
                scope,
                sha256: &file.sha256,
                question,
                status,
            }
            .to_value()
        })
        .collect();
    Ok(json!({
        "escopo": scope,
        "arquivo": relative(harness, &store::file_path(harness, scope)?),
        "decisoes": relative(harness, &decisions_file(harness, scope)?),
        "sha256": file.sha256,
        "total": own.len(),
        "pendentes": pending.len(),
        "proxima": pending.first(),
        "perguntas": own,
        "herdadas": inherited_values(harness, scope)?,
    }))
}

/// As perguntas dos projetos que citam a spec; um projeto não herda nenhuma.
fn inherited_values(harness: &Harness, scope: &str) -> anyhow::Result<Vec<Value>> {
    if is_project_id(scope) {
        return Ok(Vec::new());
    }
    let values = inherited::for_spec(harness, scope)?
        .iter()
        .map(|item| {
            View {
                id: &item.id,
                scope: &item.project,
                sha256: &item.sha256,
                question: &item.question,
                status: &item.status,
            }
            .to_value()
        })
        .collect();
    Ok(values)
}

/// Caminho a partir da pasta do harness, para a tela dizer onde as respostas ficam.
fn relative(harness: &Harness, path: &Path) -> String {
    path.strip_prefix(&harness.root)
        .unwrap_or(path)
        .display()
        .to_string()
}
