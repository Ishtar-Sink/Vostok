//! `question answer`: grava a resposta no arquivo do escopo e a registra em `work/decisoes/`.

use std::fmt;

use anyhow::{anyhow, bail, Result};

use super::inherited;
use super::state::{self, answer_mark, State};
use super::store::{file_path, Question, QuestionFile, Reply};
use crate::commands::decision;
use crate::commands::decision_answer::{current_number, ensure_scope};
use crate::harness::Harness;
use crate::support::utc_datetime;

const OTHER: &str = "outro";

pub enum Pick<'a> {
    Option(&'a str),
    Recommended,
    Other(&'a str),
}

pub struct AnswerRequest<'a> {
    pub scope: &'a str,
    pub id: &'a str,
    pub pick: Pick<'a>,
    pub comment: &'a str,
    pub origin: &'a str,
    /// Hash do arquivo de perguntas que o usuário viu; `None` aceita qualquer versão.
    pub expected_sha256: Option<&'a str>,
}

/// Por que a resposta não foi gravada; cada causa tem um código HTTP próprio no painel.
pub enum AnswerError {
    /// O escopo ou a pergunta não existe, ou a herdada não vale para a spec.
    NotFound(anyhow::Error),
    /// O arquivo do escopo mudou depois de lido por quem responde.
    Changed(String),
    /// A resposta não serve para a pergunta.
    Refused(anyhow::Error),
    /// Falha de leitura ou de gravação.
    Other(anyhow::Error),
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerError::Changed(scope) => write!(
                f,
                "as perguntas de {scope} mudaram depois de abertas; recarregue"
            ),
            AnswerError::NotFound(error)
            | AnswerError::Refused(error)
            | AnswerError::Other(error) => write!(f, "{error:#}"),
        }
    }
}

impl From<AnswerError> for anyhow::Error {
    fn from(error: AnswerError) -> Self {
        match error {
            changed @ AnswerError::Changed(_) => anyhow!("{changed}"),
            AnswerError::NotFound(error)
            | AnswerError::Refused(error)
            | AnswerError::Other(error) => error,
        }
    }
}

/// A resposta gravada: o escopo dono da pergunta, o ID nele e os avisos das decisões.
pub struct Recorded {
    pub scope: String,
    pub id: String,
    pub notices: String,
}

pub fn run(harness: &Harness, request: AnswerRequest) -> Result<()> {
    let recorded = record(harness, &request)?;
    print!("{}", recorded.notices);
    let path = file_path(harness, &recorded.scope)?;
    let relative = path.strip_prefix(&harness.root).unwrap_or(&path).display();
    println!(
        "Resposta de {} gravada em {relative} (origem {}).",
        recorded.id, request.origin
    );
    Ok(())
}

/// Grava a resposta sem escrever no terminal: no painel, a saída fechada derrubaria a gravação no
/// meio.
pub fn record(harness: &Harness, request: &AnswerRequest) -> Result<Recorded, AnswerError> {
    let (scope, id) = inherited::resolve(harness, request.scope, request.id)?;
    ensure_scope(harness, &scope).map_err(AnswerError::NotFound)?;
    let mut file = QuestionFile::load(harness, &scope).map_err(AnswerError::Other)?;
    let index = file
        .questions
        .iter()
        .position(|question| question.id == id)
        .ok_or_else(|| {
            AnswerError::NotFound(anyhow!(
                "a pergunta {id} não existe em {scope}; confira os IDs em work/perguntas/{scope}.yml"
            ))
        })?;
    if request
        .expected_sha256
        .is_some_and(|expected| expected != file.sha256)
    {
        return Err(AnswerError::Changed(scope));
    }
    let answer = checked_reply(harness, &file, index, request).map_err(AnswerError::Refused)?;
    let notices = register(harness, &mut file, index, answer).map_err(AnswerError::Other)?;
    Ok(Recorded { scope, id, notices })
}

/// Confere a pergunta e a escolha; devolve a resposta do arquivo e o texto das decisões.
fn checked_reply(
    harness: &Harness,
    file: &QuestionFile,
    index: usize,
    request: &AnswerRequest,
) -> Result<(Reply, String)> {
    ensure_answerable(file, index)?;
    let question = &file.questions[index];
    for spec in &question.draft.specs {
        ensure_scope(harness, spec)?;
    }
    build_reply(question, request, origin_mark(file, index))
}

/// Grava a resposta nas decisões do escopo e das specs citadas e no arquivo de perguntas; devolve
/// os avisos das decisões.
fn register(
    harness: &Harness,
    file: &mut QuestionFile,
    index: usize,
    (reply, text): (Reply, String),
) -> Result<String> {
    let scope = file.scope.clone();
    let question = &mut file.questions[index];
    question.replies.push(reply);
    let titulo = &question.draft.titulo;
    let mut notices = String::new();
    for target in question.draft.specs.iter().chain([&scope]) {
        let previous = current_number(harness, target, titulo)?;
        notices.push_str(&decision::answer(harness, target, titulo, &text, previous)?);
    }
    file.save(harness)?;
    Ok(notices)
}

/// Recusa a resposta à pergunta bloqueada ou que não se aplica.
fn ensure_answerable(file: &QuestionFile, index: usize) -> Result<()> {
    let status = state::statuses(&file.questions).swap_remove(index);
    let label = match status.state {
        State::Blocked => "bloqueada",
        State::NotApplicable => "não se aplica",
        _ => return Ok(()),
    };
    bail!(
        "a {} está {label}: {}",
        file.questions[index].id,
        status.reason
    )
}

/// A marca da resposta da pergunta de origem, para saber depois se ela mudou.
fn origin_mark(file: &QuestionFile, index: usize) -> String {
    let Some(dependency) = &file.questions[index].draft.depende else {
        return String::new();
    };
    file.questions
        .iter()
        .find(|candidate| candidate.id == dependency.pergunta)
        .and_then(answer_mark)
        .unwrap_or_default()
}

/// A resposta do arquivo e o texto que vai para as decisões.
fn build_reply(
    question: &Question,
    request: &AnswerRequest,
    base: String,
) -> Result<(Reply, String)> {
    let (id, draft) = (&question.id, &question.draft);
    let (opcao, texto, mut text) = match &request.pick {
        Pick::Option(raw) => {
            let option = raw.trim().to_uppercase();
            let choice = draft
                .opcoes
                .iter()
                .find(|c| c.id == option)
                .ok_or_else(|| {
                    let ids: Vec<&str> = draft.opcoes.iter().map(|c| c.id.as_str()).collect();
                    anyhow!(
                        "a opção {option} não existe na {id}; use {}",
                        ids.join(", ")
                    )
                })?;
            (
                option,
                String::new(),
                format!("{}: {}", choice.id, choice.rotulo),
            )
        }
        Pick::Recommended => {
            let choice = draft.opcoes.iter().find(|c| c.id == draft.recomendada);
            let label = choice.map(|c| c.rotulo.as_str()).unwrap_or("");
            let text = format!("{}: {label} (recomendada)", draft.recomendada);
            (draft.recomendada.clone(), String::new(), text)
        }
        Pick::Other(raw) => {
            let free = raw.trim();
            if free.is_empty() {
                bail!("a resposta Outro pede um texto: use --outro \"<texto>\"");
            }
            (
                OTHER.to_string(),
                free.to_string(),
                format!("Outro: {free}"),
            )
        }
    };
    let comentario = request.comment.trim().to_string();
    if !comentario.is_empty() {
        text.push_str(&format!(" (comentário: {comentario})"));
    }
    let reply = Reply {
        opcao,
        texto,
        comentario,
        origem: request.origin.to_string(),
        data: utc_datetime(),
        base,
    };
    Ok((reply, text))
}
