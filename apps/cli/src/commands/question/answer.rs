//! `question answer`: grava a resposta no arquivo do escopo e a registra em `work/decisoes/`.

use anyhow::{anyhow, bail, Result};

use super::format::Draft;
use super::store::{file_path, QuestionFile, Reply};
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
    let question = file.find_mut(request.id).ok_or_else(|| {
        anyhow!(
            "a pergunta {} não existe em {}; confira os IDs em work/perguntas/{}.yml",
            request.id,
            request.scope,
            request.scope
        )
    })?;
    for spec in &question.draft.specs {
        ensure_scope(harness, spec)?;
    }
    let (reply, text) = build_reply(&question.id, &question.draft, &request)?;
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

/// A resposta do arquivo e o texto que vai para as decisões.
fn build_reply(id: &str, draft: &Draft, request: &AnswerRequest) -> Result<(Reply, String)> {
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
    };
    Ok((reply, text))
}
