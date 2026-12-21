//! Perguntas dos projetos que citam a spec e o ID `PRJ-NNN/Q-NN` usado para respondê-las.

use std::fs;

use anyhow::{anyhow, Result};

use super::answer::AnswerError;
use super::state::{self, Status};
use super::store::{file_path, Question, QuestionFile};
use crate::commands::task::is_spec_id;
use crate::harness::Harness;

const ID_SEPARATOR: char = '/';
const PROJECT_PREFIX: &str = "PRJ-";

pub struct Inherited {
    pub id: String,
    /// O projeto dono do arquivo em que a pergunta mora.
    pub project: String,
    /// Hash do arquivo do projeto.
    pub sha256: String,
    pub question: Question,
    pub status: Status,
}

/// As perguntas dos projetos cuja lista `specs` tem a spec, com o estado calculado no projeto.
pub fn for_spec(harness: &Harness, spec: &str) -> Result<Vec<Inherited>> {
    let path = file_path(harness, spec)?;
    let Some(folder) = path.parent().filter(|folder| folder.is_dir()) else {
        return Ok(Vec::new());
    };
    let mut projects: Vec<String> = fs::read_dir(folder)?
        .filter_map(|entry| entry.ok()?.path().file_stem()?.to_str().map(String::from))
        .filter(|stem| stem.starts_with(PROJECT_PREFIX))
        .collect();
    projects.sort();
    let mut found = Vec::new();
    for project in projects {
        let file = QuestionFile::load(harness, &project)?;
        let statuses = state::statuses(&file.questions);
        for (question, status) in file.questions.into_iter().zip(statuses) {
            if question.draft.specs.iter().any(|listed| listed == spec) {
                let id = format!("{project}{ID_SEPARATOR}{}", question.id);
                found.push(Inherited {
                    id,
                    project: project.clone(),
                    sha256: file.sha256.clone(),
                    question,
                    status,
                });
            }
        }
    }
    Ok(found)
}

/// Troca o ID `PRJ-NNN/Q-NN` pelo par (projeto, pergunta); o ID simples segue no escopo dado.
pub fn resolve(harness: &Harness, scope: &str, id: &str) -> Result<(String, String), AnswerError> {
    let Some((project, question_id)) = id.split_once(ID_SEPARATOR) else {
        return Ok((scope.to_string(), id.to_string()));
    };
    if !is_spec_id(scope) {
        return Err(AnswerError::NotFound(anyhow!(
            "o ID {id} só vale em escopo de spec; use o escopo {project}"
        )));
    }
    let file = QuestionFile::load(harness, project).map_err(AnswerError::Other)?;
    if file.questions.is_empty() {
        return Err(AnswerError::NotFound(anyhow!(
            "o projeto {project} não existe ou não tem perguntas"
        )));
    }
    let question = file
        .questions
        .iter()
        .find(|candidate| candidate.id == question_id)
        .ok_or_else(|| {
            AnswerError::NotFound(anyhow!("a pergunta {question_id} não existe em {project}"))
        })?;
    if !question.draft.specs.iter().any(|listed| listed == scope) {
        return Err(AnswerError::NotFound(anyhow!(
            "a {id} não vale para a {scope}: a spec não está em specs da pergunta"
        )));
    }
    Ok((project.to_string(), question_id.to_string()))
}
