//! O próximo passo de uma spec `implemented`, do conteúdo ao arquivamento (SPEC-113, RF-01). Só
//! leitura: não conta como validação do conteúdo.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use anyhow::{Context, Result};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::finalize::Finalization;
use crate::commands::finalize_light::content_is_light;
use crate::commands::guide::report::Step;
use crate::harness::Harness;

const SKILL: &str = "finalize-spec";
const DOCUMENTS: [&str; 3] = ["executive", "technical", "evidence"];

pub(crate) fn step(harness: &Harness, id: &str) -> Result<Step> {
    let finalization = Finalization::open(harness.clone(), id)?;
    let content = finalization.content_path()?;
    if !content.exists() {
        return Ok(start_step(id));
    }
    fs::read_to_string(&content)
        .with_context(|| format!("não foi possível ler {}", content.display()))?;
    let problems = finalization.content_errors()?;
    if !problems.is_empty() {
        return Ok(fix_step(id, content_is_light(&finalization)).missing(problems));
    }
    if !documents_are_current(&finalization, &content)? {
        return Ok(Step::run(format!("vostok finalize build {id}")));
    }
    let taken = finalization.archive_problems()?;
    if !taken.is_empty() {
        return Ok(destination_step(id).missing(taken));
    }
    Ok(Step::run(format!("vostok finalize archive {id}")))
}

fn start_step(id: &str) -> Step {
    Step::stop(
        StopKind::User,
        "a spec está implementada e espera a finalização",
        format!("perguntar ao usuário se a spec pode ser finalizada e, com o sim, seguir a skill {SKILL}, a partir de `vostok finalize create {id}`"),
    )
    .skill(SKILL)
}

/// O conteúdo da finalização leve é montado pela CLI e nunca é editado à mão.
fn fix_step(id: &str, light: bool) -> Step {
    let (reason, action) = if light {
        (
            "o conteúdo montado pela CLI tem problemas",
            "resolver a origem do que está em `Falta:`, sem editar o conteúdo, pela skill",
        )
    } else {
        (
            "o conteúdo da finalização está incompleto ou inválido",
            "corrigir no conteúdo o que está em `Falta:` pela skill",
        )
    };
    Step::stop(
        StopKind::Agent,
        reason,
        format!("{action} {SKILL} e conferir com `vostok finalize validate {id}`"),
    )
    .skill(SKILL)
}

fn destination_step(id: &str) -> Step {
    Step::stop(
        StopKind::User,
        "o destino do arquivamento já existe",
        format!("perguntar ao usuário o que fazer com o que está em `Falta:` e, com o destino livre, rodar `vostok finalize archive {id}`"),
    )
    .skill(SKILL)
}

/// Os três documentos existem e nenhum é mais antigo que o conteúdo.
fn documents_are_current(finalization: &Finalization, content: &Path) -> Result<bool> {
    let edited = modified(content)?;
    for kind in DOCUMENTS {
        let document = finalization.document_path(kind)?;
        if !document.is_file() || modified(&document)? < edited {
            return Ok(false);
        }
    }
    Ok(true)
}

fn modified(path: &Path) -> Result<SystemTime> {
    fs::metadata(path)
        .and_then(|data| data.modified())
        .with_context(|| format!("não foi possível ler a data de {}", path.display()))
}
