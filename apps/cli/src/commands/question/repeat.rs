//! Separa da rodada as perguntas já respondidas e reescreve as dependências que apontavam para
//! o número provisório delas.

use std::collections::HashMap;

use super::format::Round;
use super::state::answer_mark;
use super::store::{question_id, QuestionFile};

pub struct Repeated {
    pub title: String,
    pub id: String,
    pub current: String,
}

fn normalize(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Tira de `round` as perguntas cujo título já tem resposta no arquivo e devolve os avisos.
pub fn split(file: &QuestionFile, round: &mut Round) -> Vec<Repeated> {
    let base = file.last_number();
    let mut mapping: HashMap<String, String> = HashMap::new();
    let mut repeated = Vec::new();
    let mut keep = Vec::new();
    let mut kept = 0;
    for (position, draft) in round.drafts.iter().enumerate() {
        let provisional = question_id(base + 1 + position as u32);
        let title = normalize(&draft.titulo);
        let existing = file
            .questions
            .iter()
            .find(|q| normalize(&q.draft.titulo) == title && !q.replies.is_empty());
        if let Some(question) = existing {
            mapping.insert(provisional, question.id.clone());
            repeated.push(Repeated {
                title: draft.titulo.clone(),
                id: question.id.clone(),
                current: answer_mark(question).unwrap_or_default(),
            });
            keep.push(false);
            continue;
        }
        kept += 1;
        mapping.insert(provisional, question_id(base + kept));
        keep.push(true);
    }
    let mut flags = keep.into_iter();
    round.drafts.retain(|_| flags.next().unwrap_or(true));
    for dependency in round.drafts.iter_mut().filter_map(|d| d.depende.as_mut()) {
        if let Some(target) = mapping.get(&dependency.pergunta) {
            dependency.pergunta = target.clone();
        }
    }
    repeated
}
