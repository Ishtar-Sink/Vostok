//! O que falta e o próximo passo do projeto: `vostok project next` (SPEC-113, RF-03). Só leitura.

use std::fs;

use anyhow::{bail, Context, Result};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::guide::candidates::{project_state, spec_stages};
use crate::commands::guide::report::{Report, Step};
use crate::commands::project::{self, ProjectState};
use crate::commands::project_questions::{open_in_file, open_questions};
use crate::harness::Harness;
use crate::support::markdown_section;

const LEVEL: &str = "projeto";
const BRIEF_SECTIONS: [&str; 3] = ["Objetivo", "Escopo", "Fora do escopo"];
const DRAFT: &str = "draft";
const APPROVED: &str = "approved";
const READY_STAGES: [&str; 2] = ["refined", "approved"];
const ENDED_STAGES: [&str; 2] = ["archived", "cancelled"];

/// Uma spec filha e a etapa em que ela está.
struct Child {
    id: String,
    stage: String,
}

pub(crate) fn project(harness: &Harness, project_id: &str) -> Result<Report> {
    let state = project_state(harness, project_id)?;
    let step = step_of(harness, project_id, &state)?;
    Ok(step.into_report(LEVEL, project_id, &state.status))
}

fn step_of(harness: &Harness, id: &str, state: &ProjectState) -> Result<Step> {
    match state.status.as_str() {
        "archived" => Ok(Step::run("nada a fazer")),
        "closed" => Ok(Step::stop(
            StopKind::User,
            "o projeto está fechado e só falta arquivar",
            format!("perguntar ao usuário se o projeto pode ser arquivado e, com o sim, rodar `vostok project archive {id}`"),
        )),
        other if !project::PROJECT_STATUSES.contains(&other) => bail!(
            "o projeto {id} está com status desconhecido: '{other}'; corrija o estado.yml para {}",
            project::PROJECT_STATUSES.join(", ")
        ),
        _ if state.is_paused() => Ok(paused(id, state)),
        DRAFT => draft_step(harness, id),
        "proposed" => proposed_step(harness, id, state),
        _ => running_step(harness, id, state),
    }
}

fn paused(id: &str, state: &ProjectState) -> Step {
    let text = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_string());
    Step::stop(
        StopKind::User,
        format!(
            "o projeto está pausado desde {}: {}",
            text(&state.paused_at),
            text(&state.paused_reason)
        ),
        format!("perguntar ao usuário se retoma o projeto e, com o sim, rodar `vostok project resume {id}`"),
    )
    .skill("adjust-project")
}

fn draft_step(harness: &Harness, id: &str) -> Result<Step> {
    let skill = "decompose-project";
    let mut missing = brief_gaps(harness, id)?;
    missing.extend(project::decomposition_errors(harness, id)?);
    let ready = missing.is_empty();
    let questions = open_questions(harness, id)?;
    missing.extend(
        questions
            .iter()
            .map(|text| format!("pergunta aberta {text}")),
    );
    if !ready {
        return Ok(Step::stop(
            StopKind::Agent,
            "o brief ou a decomposição está incompleto",
            format!("completar o que está em `Falta:` pela skill {skill}"),
        )
        .skill(skill)
        .missing(missing));
    }
    if missing.is_empty() {
        return Ok(Step::run(format!("vostok project mark-proposed {id}")));
    }
    Ok(Step::stop(
        StopKind::User,
        "a decomposição tem pergunta sem resposta",
        format!(
            "perguntar ao usuário as perguntas abertas e gravar as respostas pela skill {skill}"
        ),
    )
    .skill(skill)
    .missing(missing))
}

fn brief_gaps(harness: &Harness, id: &str) -> Result<Vec<String>> {
    let path = project::project_dir(harness, id).join(project::BRIEF_FILE);
    let brief = fs::read_to_string(&path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let mut gaps: Vec<String> = BRIEF_SECTIONS
        .iter()
        .filter(|title| !is_filled(&brief, title))
        .map(|title| format!("{}: seção \"{title}\" sem conteúdo", project::BRIEF_FILE))
        .collect();
    if project::project_requirements(&brief).is_empty() {
        gaps.push(format!("{}: nenhum requisito RP-NN", project::BRIEF_FILE));
    }
    Ok(gaps)
}

/// A linha inteira em itálico é a instrução do template, não conteúdo.
fn is_filled(brief: &str, title: &str) -> bool {
    let section = markdown_section(brief, title).unwrap_or_default();
    section
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && !(line.starts_with('_') && line.ends_with('_')))
}

fn proposed_step(harness: &Harness, id: &str, state: &ProjectState) -> Result<Step> {
    if let Some(step) = manual_edit(harness, id, state)? {
        return Ok(step);
    }
    let problems = project::decomposition_errors(harness, id)?;
    if !problems.is_empty() {
        return Ok(Step::stop(
            StopKind::Agent,
            "a decomposição tem problemas",
            "corrigir o que está em `Falta:` pela skill adjust-project",
        )
        .skill("adjust-project")
        .missing(problems));
    }
    Ok(Step::stop(
        StopKind::User,
        "a decomposição espera a aprovação do usuário",
        format!("mostrar ao usuário a decomposição e a versão de `vostok project validate {id}`, perguntar se aprova e, com o sim, rodar `vostok project approve {id} --version <versão mostrada ao usuário>`"),
    )
    .skill("approve-project"))
}

fn manual_edit(harness: &Harness, id: &str, state: &ProjectState) -> Result<Option<Step>> {
    let current = project::decomposition_hash(harness, id)?;
    let edited = state.decomposition_hash.as_deref() != Some(current.as_str());
    Ok(edited.then(|| Step::run(format!("vostok project adjust record-manual {id}"))))
}

/// Projeto `approved` ou `clear`: o refinamento das filhas, o `clear`, as specs abertas e o fechamento.
fn running_step(harness: &Harness, id: &str, state: &ProjectState) -> Result<Step> {
    let children = staged_children(harness, id)?;
    if state.status == APPROVED {
        if let Some(step) = manual_edit(harness, id, state)? {
            return Ok(step);
        }
        if children.iter().any(|child| child.stage == DRAFT) {
            return refine_step(harness, id, &children);
        }
        if children
            .iter()
            .all(|child| READY_STAGES.contains(&child.stage.as_str()))
        {
            return clear_step(harness, id);
        }
    }
    match first_open(harness, id, &children)? {
        Some(spec_id) => Ok(Step::run(format!("vostok spec next {spec_id}"))),
        None => close_step(harness, id),
    }
}

/// A etapa é a do `candidates`; a filha arquivada ou cancelada fica com o status do arquivo.
fn staged_children(harness: &Harness, id: &str) -> Result<Vec<Child>> {
    let mut stages = spec_stages(harness)?;
    let children = project::children(harness, id)?;
    Ok(children
        .into_iter()
        .map(|child| Child {
            stage: stages.remove(&child.id).unwrap_or(child.status),
            id: child.id,
        })
        .collect())
}

fn refine_step(harness: &Harness, id: &str, children: &[Child]) -> Result<Step> {
    let questions = open_in_file(harness, id)?.unwrap_or_default();
    let mut missing: Vec<String> = questions
        .iter()
        .map(|open| format!("pergunta {} ({}): {}", open.id, open.state, open.title))
        .collect();
    let drafts = children.iter().filter(|child| child.stage == DRAFT);
    missing.extend(drafts.map(|child| format!("{} está em draft", child.id)));
    let step = match questions.first() {
        Some(first) => Step::stop(
            StopKind::User,
            "o refinamento espera a resposta do usuário",
            format!("perguntar ao usuário a primeira pergunta aberta (`vostok question show {id} {}`) e gravar a resposta pela skill refine-project", first.id),
        ),
        None => Step::stop(
            StopKind::Agent,
            "há spec filha em rascunho",
            "refinar as filhas em rascunho pela skill refine-project",
        ),
    };
    Ok(step.skill("refine-project").missing(missing))
}

fn clear_step(harness: &Harness, id: &str) -> Result<Step> {
    let gaps = project::clear_gaps(harness, id)?;
    if gaps.is_empty() {
        return Ok(Step::stop(
            StopKind::User,
            "todas as specs filhas estão prontas para o clear",
            format!("perguntar ao usuário se o projeto pode ir a clear e, com o sim, rodar `vostok project mark-clear {id}`"),
        )
        .skill("refine-project"));
    }
    Ok(Step::stop(
        StopKind::Agent,
        "falta resolver o que impede o clear",
        "resolver o que está em `Falta:`, as specs pela skill adjust-spec e o projeto pela skill adjust-project",
    )
    .skill("adjust-project")
    .missing(gaps))
}

/// A primeira filha aberta na ordem do `project plan`; as de fora da decomposição vêm depois, por ID.
fn first_open(harness: &Harness, id: &str, children: &[Child]) -> Result<Option<String>> {
    let open: Vec<&str> = children
        .iter()
        .filter(|child| !ENDED_STAGES.contains(&child.stage.as_str()))
        .map(|child| child.id.as_str())
        .collect();
    if open.is_empty() {
        return Ok(None);
    }
    let ordered = match project::spec_waves(&project::project_proposed(harness, id)?) {
        Ok(ordered) => ordered,
        Err(cyclic) => bail!(
            "a ordem das specs de {id} não pôde ser calculada: dependência circular entre as specs propostas: {}; corrija a decomposição pela skill adjust-project",
            cyclic.join(", ")
        ),
    };
    let first = ordered
        .iter()
        .filter_map(|row| row.proposed.spec.as_deref())
        .find(|spec_id| open.contains(spec_id))
        .or(open.first().copied());
    Ok(first.map(str::to_string))
}

fn close_step(harness: &Harness, id: &str) -> Result<Step> {
    let lost = project::missing_children(harness, id)?;
    if !lost.is_empty() {
        let file = project::DECOMPOSITION_FILE;
        let missing = lost
            .iter()
            .map(|spec_id| format!("{spec_id} citada em {file} não foi encontrada"));
        return Ok(Step::stop(
            StopKind::Agent,
            "a decomposição cita spec que não existe",
            "resolver o que está em `Falta:` pela skill adjust-project",
        )
        .skill("adjust-project")
        .missing(missing.collect()));
    }
    Ok(Step::stop(
        StopKind::User,
        "nenhuma spec filha está aberta",
        format!("perguntar ao usuário se o projeto pode ser fechado e, com o sim, rodar `vostok project close {id}`"),
    ))
}
