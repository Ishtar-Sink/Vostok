//! Versão da decomposição mostrada: a aprovação do projeto só vale para o que o usuário viu.

use std::fs;

use anyhow::{bail, Context, Result};

use crate::commands::loops::{self, Counters, Observation, Scope, Signal, Target};
use crate::commands::project::{
    current_ids, decomposition_errors, existing_project, problem_lines, with_loops_block,
    DECOMPOSITION_FILE,
};
use crate::commands::shown_version::{print_version, require, version_of};
use crate::harness::Harness;

fn shown_content(harness: &Harness, project_id: &str) -> Result<Vec<u8>> {
    let path = existing_project(harness, project_id)?.join(DECOMPOSITION_FILE);
    fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))
}

pub(crate) fn print_shown(harness: &Harness, project_id: &str) -> Result<()> {
    print_version(&shown_content(harness, project_id)?);
    Ok(())
}

/// Recusa antes de qualquer gravação quando `version` não é a da decomposição atual.
pub(crate) fn require_shown(
    harness: &Harness,
    project_id: &str,
    version: Option<&str>,
) -> Result<()> {
    let current = version_of(&shown_content(harness, project_id)?);
    let show_command = format!("vostok project validate {project_id}");
    require(&current, version, &show_command)
}

/// Soma as recusas seguidas do `project validate` e devolve o bloco de voltas, se houver.
fn count_validation(harness: &Harness, project_id: &str, refused: Option<usize>) -> String {
    let scope = Scope::Project(project_id.to_string());
    let target = Target::Project(project_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    let key = loops::counter_key(Signal::RejectedValidation, &target);
    let Some(problems) = refused else {
        counters.reset(&key);
        counters.save();
        return String::new();
    };
    let count = counters.streak(&key, "recusada");
    counters.save();
    let found = loops::observe(
        harness,
        &scope,
        Observation {
            signal: Signal::RejectedValidation,
            target,
            signature: loops::signature(&["validacao-recusada", project_id]),
            count,
            detail: format!(
                "project validate recusado {count} vezes seguidas: {problems} problemas"
            ),
        },
    );
    loops::block_for(harness, &scope, &found.into_iter().collect::<Vec<_>>())
}

pub(crate) fn validate(harness: &Harness, project_id: &str) -> Result<()> {
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        let block = count_validation(harness, project_id, Some(problems.len()));
        bail!(with_loops_block(
            format!(
                "a decomposição de {project_id} tem problemas:\n{}",
                problem_lines(&problems)
            ),
            block
        ));
    }
    count_validation(harness, project_id, None);
    let count = current_ids(harness, project_id)?.len();
    println!("Decomposição de {project_id} válida: {count} specs propostas.");
    print_shown(harness, project_id)
}
