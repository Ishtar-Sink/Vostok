//! `question answer`: grava a resposta no arquivo do escopo e a registra em `work/decisoes/`.

use anyhow::{anyhow, bail, Result};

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
}

pub fn run(harness: &Harness, request: AnswerRequest) -> Result<()> {
    ensure_scope(harness, request.scope)?;
    let mut file = QuestionFile::load(harness, request.scope)?;
    let index = file
        .questions
        .iter()
        .position(|question| question.id == request.id)
        .ok_or_else(|| {
            anyhow!(
                "a pergunta {} não existe em {}; confira os IDs em work/perguntas/{}.yml",
                request.id,
                request.scope,
                request.scope
            )
        })?;
    ensure_answerable(&file, index)?;
    let base = origin_mark(&file, index);
    let question = &mut file.questions[index];
    for spec in &question.draft.specs {
        ensure_scope(harness, spec)?;
    }
    let (reply, text) = build_reply(question, &request, base)?;
    let titulo = question.draft.titulo.clone();
    let targets: Vec<String> = question
        .draft
        .specs
        .iter()
        .cloned()
        .chain([request.scope.to_string()])
        .collect();
    question.replies.push(reply);
    for target in &targets {
        let previous = current_number(harness, target, &titulo)?;
        decision::answer(harness, target, &titulo, &text, previous)?;
    }
    file.save(harness)?;
    let path = file_path(harness, request.scope)?;
    let relative = path.strip_prefix(&harness.root).unwrap_or(&path).display();
    println!(
        "Resposta de {} gravada em {relative} (origem {}).",
        request.id, request.origin
    );
    Ok(())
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
