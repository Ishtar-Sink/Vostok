//! Validação da dependência entre perguntas na gravação da rodada.

use anyhow::{anyhow, bail, Result};

use super::store::Question;

const PATH_SEPARATOR: &str = " -> ";

/// Recusa dependência para pergunta ou opção que não existe e dependência em ciclo.
pub fn validate(existing: &[Question], added: &[Question]) -> Result<()> {
    for question in added {
        check_target(existing, added, question)?;
    }
    for question in added {
        check_cycle(added, question)?;
    }
    Ok(())
}

fn check_target(existing: &[Question], added: &[Question], question: &Question) -> Result<()> {
    let Some(dependency) = &question.draft.depende else {
        return Ok(());
    };
    let origin = existing
        .iter()
        .chain(added)
        .find(|candidate| candidate.id == dependency.pergunta)
        .ok_or_else(|| {
            anyhow!(
                "depende: a {} aponta para {}, que não existe",
                question.id,
                dependency.pergunta
            )
        })?;
    let Some(option) = &dependency.opcao else {
        return Ok(());
    };
    if origin
        .draft
        .opcoes
        .iter()
        .any(|choice| &choice.id == option)
    {
        return Ok(());
    }
    let ids: Vec<&str> = origin.draft.opcoes.iter().map(|c| c.id.as_str()).collect();
    bail!(
        "depende: a {} pede a opção {option} da {}, que não existe (use {})",
        question.id,
        origin.id,
        ids.join(", ")
    )
}

fn check_cycle(added: &[Question], start: &Question) -> Result<()> {
    let mut path = vec![start.id.clone()];
    let mut current = start;
    while let Some(dependency) = &current.draft.depende {
        let target = dependency.pergunta.clone();
        if path.contains(&target) {
            path.push(target);
            bail!(
                "depende: ciclo entre perguntas ({})",
                path.join(PATH_SEPARATOR)
            );
        }
        path.push(target.clone());
        match added.iter().find(|candidate| candidate.id == target) {
            Some(next) => current = next,
            None => break,
        }
    }
    Ok(())
}
