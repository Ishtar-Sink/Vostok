//! O que falta e o próximo passo da spec: `vostok spec next` (SPEC-113, RF-01). Só leitura.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::guide::candidates::spec_state;
use crate::commands::guide::report::{Report, Step};
use crate::commands::guide::{finalize_next, plan_next};
use crate::commands::plan::Workspace;
use crate::commands::review_rounds;
use crate::commands::spec::{
    find_by_id, id_list_field, join_pt, open_pending, refined_errors, Specs,
};
use crate::harness::Harness;
use crate::support::markdown_cell;

const LEVEL: &str = "spec";
const REVIEW_FLOW: &str = "spec";
const PENDING_NUMBER: usize = 1;

pub(crate) fn spec(harness: &Harness, spec_id: &str) -> Result<Report> {
    let state = spec_state(harness, spec_id)?;
    let step = step(harness, spec_id, &state.stage)?;
    Ok(step.into_report(LEVEL, spec_id, &state.status))
}

fn step(harness: &Harness, id: &str, stage: &str) -> Result<Step> {
    let specs = Specs {
        harness: harness.clone(),
    };
    match stage {
        "draft" => draft_step(&specs, id),
        "refined" => refined_step(&specs, id),
        "implemented" => finalize_next::step(harness, id),
        _ => plan_next::step(harness, id, stage),
    }
}

fn draft_step(specs: &Specs, id: &str) -> Result<Step> {
    let Some(refined) = find_by_id(&specs.refined_dir()?, id) else {
        return unrefined_step(specs, id);
    };
    let problems = refined_errors(specs, &refined)?;
    if problems.is_empty() {
        return Ok(Step::run(format!("vostok spec mark-refined {id}")));
    }
    Ok(Step::stop(
        StopKind::Agent,
        "a spec refinada está incompleta ou inválida",
        "corrigir o que está em `Falta:` pela skill refine-spec",
    )
    .skill("refine-spec")
    .missing(problems))
}

/// O `spec refine` recusa o arquivo que já existe, mesmo o que não traz o ID da spec.
fn unrefined_step(specs: &Specs, id: &str) -> Result<Step> {
    let draft = find_by_id(&specs.draft_dir()?, id).unwrap_or_default();
    let name = draft.file_name().unwrap_or_default();
    let refined = specs.refined_dir()?.join(name);
    if refined.is_file() {
        bail!(
            "{} não pôde ser lido como a refinada de {id}; corrija o front-matter dele",
            refined.display()
        );
    }
    Ok(Step::stop(
        StopKind::Agent,
        "a spec ainda não foi refinada",
        format!("refinar pela skill refine-spec, com `vostok spec refine {id} <tipo>`"),
    )
    .skill("refine-spec"))
}

fn refined_step(specs: &Specs, id: &str) -> Result<Step> {
    let dir = specs.refined_dir()?;
    let refined = find_by_id(&dir, id).with_context(|| {
        format!(
            "a refinada de {id} não foi encontrada em {}; restaure o arquivo",
            dir.display()
        )
    })?;
    if !Workspace::new(specs.harness.clone()).hash_unchanged(&refined)? {
        return Ok(Step::run(format!("vostok spec adjust record-manual {id}")));
    }
    let mut missing = refined_errors(specs, &refined)?;
    let valid = missing.is_empty();
    let pending: Vec<String> = open_pending(specs, &refined)?
        .iter()
        .map(|row| markdown_cell(row, PENDING_NUMBER))
        .collect();
    missing.extend(pending.iter().map(|id| format!("pendência aberta: {id}")));
    let step = if !valid {
        invalid_step()
    } else if unreviewed(&specs.harness, id)? {
        review_step(id)
    } else if !pending.is_empty() {
        pending_step(&pending)
    } else {
        approval_step(id, &refined)
    };
    Ok(step.missing(missing))
}

fn invalid_step() -> Step {
    Step::stop(
        StopKind::Agent,
        "a spec tem problemas de validação",
        "corrigir o que está em `Falta:` pela skill adjust-spec",
    )
    .skill("adjust-spec")
}

fn unreviewed(harness: &Harness, id: &str) -> Result<bool> {
    Ok(review_rounds::enabled(harness, REVIEW_FLOW)?
        && review_rounds::current_round(harness, REVIEW_FLOW, id)?.is_none())
}

fn review_step(id: &str) -> Step {
    Step::stop(
        StopKind::Agent,
        "a versão atual da spec não tem revisão registrada",
        format!("rodar `vostok review brief spec {id}`, passar o roteiro ao revisor e gravar a resposta com `vostok review record spec {id}`"),
    )
}

fn pending_step(pending: &[String]) -> Step {
    let which = match pending {
        [only] => format!("a pendência {only}"),
        many => format!("as pendências {}", join_pt(many)),
    };
    Step::stop(
        StopKind::User,
        "a spec tem pendência sem resposta",
        format!("perguntar ao usuário {which} e ajustar pela skill adjust-spec"),
    )
    .skill("adjust-spec")
}

/// Com `changed_ids`, a spec já tem tarefas, e a aprovação é uma reaprovação (CB-03).
fn approval_step(id: &str, refined: &Path) -> Step {
    let (reason, shown) = if id_list_field(refined, "changed_ids").is_empty() {
        ("a spec espera a aprovação do usuário", "a spec".to_string())
    } else {
        (
            "a spec foi ajustada depois de planejada e espera a reaprovação do usuário",
            format!("a spec, o impacto de `vostok spec impact {id}`"),
        )
    };
    Step::stop(
        StopKind::User,
        reason,
        format!("mostrar ao usuário {shown} e a versão de `vostok spec approve validate {id}`, perguntar se aprova e, com o sim, rodar `vostok spec approve approve {id} --version <versão mostrada ao usuário>`"),
    )
    .skill("approve-spec")
}
