//! `question show`: a pergunta em Markdown, na ordem do formulário.

use anyhow::{anyhow, Result};

use super::inherited;
use super::state::{self, Status};
use super::store::{Question, QuestionFile};
use crate::commands::decision_answer::ensure_scope;
use crate::harness::Harness;

pub fn run(harness: &Harness, scope: &str, id: &str) -> Result<()> {
    ensure_scope(harness, scope)?;
    let (target, question_id) = inherited::resolve(harness, scope, id)?;
    let file = QuestionFile::load(harness, &target)?;
    let index = file
        .questions
        .iter()
        .position(|question| question.id == question_id)
        .ok_or_else(|| {
            anyhow!("a pergunta {id} não existe em {target}; confira os IDs com vostok question list {target}")
        })?;
    let status = state::statuses(&file.questions).swap_remove(index);
    println!("{}", render(id, &file.questions[index], &status));
    Ok(())
}

fn render(id: &str, question: &Question, status: &Status) -> String {
    let draft = &question.draft;
    let mut out = vec![format!("## {id}: {}", draft.titulo)];
    let estado = match status.reason.is_empty() {
        true => status.state.key().to_string(),
        false => format!("{} ({})", status.state.key(), status.reason),
    };
    out.push(format!("**Estado:** {estado}"));
    out.push(format!("**Decide:** {}", draft.decide));
    field(&mut out, "Hoje", &draft.hoje);
    field(&mut out, "A spec prevê", &draft.spec_preve);
    out.push("**Opções:**".to_string());
    for choice in &draft.opcoes {
        let mark = match choice.id == draft.recomendada {
            true => " (recomendada)",
            false => "",
        };
        out.push(format!(
            "- **{}** {}{mark}: {}",
            choice.id, choice.rotulo, choice.consequencia
        ));
    }
    out.push(format!(
        "**Recomendada:** {}. {}",
        draft.recomendada, draft.porque
    ));
    field(&mut out, "Sugerido em", &draft.sugerido_em);
    if let Some(code) = &draft.codigo {
        out.push("**Código:**".to_string());
        for (label, body) in [("Antes", &code.antes), ("Depois", &code.depois)] {
            out.push(format!("{label}:\n```{}\n{body}\n```", code.linguagem));
        }
    }
    field(&mut out, "Exemplo", &draft.exemplo);
    if !draft.specs.is_empty() {
        out.push(format!("**Specs:** {}", draft.specs.join(", ")));
    }
    if let Some(dependency) = &draft.depende {
        let option = dependency
            .opcao
            .as_ref()
            .map(|option| format!(" (opção {option})"))
            .unwrap_or_default();
        out.push(format!("**Depende:** {}{option}", dependency.pergunta));
    }
    answer_lines(&mut out, question);
    out.join("\n")
}

fn field(out: &mut Vec<String>, label: &str, text: &str) {
    if !text.is_empty() {
        out.push(format!("**{label}:** {text}"));
    }
}

fn answer_lines(out: &mut Vec<String>, question: &Question) {
    let Some(reply) = question.replies.last() else {
        return;
    };
    let choice = match reply.opcao.as_str() {
        "outro" => format!("Outro: {}", reply.texto),
        option => option.to_string(),
    };
    let mut line = format!(
        "**Resposta vigente:** {choice} ({}, {})",
        reply.origem, reply.data
    );
    if !reply.comentario.is_empty() {
        line.push_str(&format!(" comentário: {}", reply.comentario));
    }
    out.push(line);
    out.push(format!(
        "**Respostas anteriores:** {}",
        question.replies.len() - 1
    ));
}
