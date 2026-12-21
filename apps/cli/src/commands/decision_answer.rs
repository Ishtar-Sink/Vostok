//! Leitura das respostas gravadas em `work/decisoes/` pelo `decision answer` (SPEC-082, SPEC-105).

use std::fs;

use anyhow::Result;

use super::decision::{decisions_path, row_parts, ANSWER_STAGE};
use crate::commands::loops::{self, Observation, Scope, Signal, Target};
use crate::commands::project::{self, ProjectState};
use crate::commands::spec;
use crate::harness::Harness;
use crate::support::markdown_table_rows;

/// A pergunta já respondida no projeto e repetida na spec conta como a segunda vez.
const PROJECT_REPEAT_COUNT: u32 = 2;

pub(crate) struct Answer {
    pub(crate) number: u64,
    pub(crate) signature: String,
    pub(crate) replaces: Option<u64>,
    pub(crate) text: String,
}

pub(crate) fn answers(content: &str) -> Vec<Answer> {
    markdown_table_rows(content)
        .iter()
        .filter_map(|row| row_parts(row))
        .filter(|parts| parts.stage == ANSWER_STAGE)
        .map(|parts| {
            let mut signature = String::new();
            let mut replaces = None;
            for item in parts.source.split(", ") {
                if let Some(value) = item.strip_prefix("assinatura ") {
                    signature = value.trim().to_string();
                } else if let Some(value) = item.strip_prefix("substitui ") {
                    replaces = value.trim().parse().ok();
                }
            }
            Answer {
                number: parts.number,
                signature,
                replaces,
                text: parts.text.replace("\\|", "|"),
            }
        })
        .collect()
}

/// As respostas de mesma assinatura que nenhuma outra substitui.
pub(crate) fn current_answers<'a>(existing: &'a [Answer], signature: &str) -> Vec<&'a Answer> {
    existing
        .iter()
        .filter(|a| a.signature == signature)
        .filter(|a| !existing.iter().any(|o| o.replaces == Some(a.number)))
        .collect()
}

/// Resposta vigente do projeto da spec para a pergunta: (projeto, número, texto).
pub(crate) fn project_current_answer(
    harness: &Harness,
    spec_id: &str,
    signature: &str,
) -> Option<(String, u64, String)> {
    let parent = project::parent_of(harness, spec_id)?;
    let content = fs::read_to_string(decisions_path(harness, &parent).ok()?).ok()?;
    let existing = answers(&content);
    let last = current_answers(&existing, signature).last().copied()?;
    Some((parent, last.number, last.text.clone()))
}

/// Aviso de pergunta já respondida no escopo ou no projeto da spec, com a volta que ele registra;
/// vazio quando a pergunta é nova. `existing` são as respostas de antes da gravação.
pub(super) fn repeated_notice(
    harness: &Harness,
    spec_id: &str,
    existing: &[Answer],
    signature: &str,
) -> String {
    let is_project = project::is_project_id(spec_id);
    let current = current_answers(existing, signature);
    let (line, scope, count, detail) = if let Some(last) = current.last() {
        let scope = match is_project {
            true => Scope::Project(spec_id.into()),
            false => Scope::Spec(spec_id.into()),
        };
        (
            format!("Já respondida na resposta {}: {}\n", last.number, last.text),
            scope,
            current.len() as u32 + 1,
            format!("resposta vigente {}: {}", last.number, last.text),
        )
    } else {
        let inherited = match is_project {
            true => None,
            false => project_current_answer(harness, spec_id, signature),
        };
        let Some((parent, number, text)) = inherited else {
            return String::new();
        };
        (
            format!("Já respondida no {parent}, resposta {number}: {text}\n"),
            Scope::Project(parent.clone()),
            PROJECT_REPEAT_COUNT,
            format!("resposta vigente do {parent}, {number}: {text}"),
        )
    };
    let observation = Observation {
        signal: Signal::RepeatedQuestion,
        target: Target::Spec(spec_id.into()),
        signature: signature.to_string(),
        count,
        detail,
    };
    match loops::observe(harness, &scope, observation) {
        Some(volta) => line + &loops::block_for(harness, &scope, &[volta]),
        None => line,
    }
}

/// Confere que o escopo existe (projeto ou spec) e diz se ele é um projeto.
pub(crate) fn ensure_scope(harness: &Harness, id: &str) -> Result<bool> {
    let is_project = project::is_project_id(id);
    if is_project {
        ProjectState::load(harness, id)?;
    } else {
        spec::autonomy_state(harness, id)?;
    }
    Ok(is_project)
}

/// Número da resposta vigente do escopo para a pergunta, quando há.
pub(crate) fn current_number(harness: &Harness, id: &str, pergunta: &str) -> Result<Option<u64>> {
    let content = fs::read_to_string(decisions_path(harness, id)?).unwrap_or_default();
    let existing = answers(&content);
    let signature = loops::signature(&[pergunta.trim()]);
    Ok(current_answers(&existing, &signature)
        .last()
        .map(|last| last.number))
}
