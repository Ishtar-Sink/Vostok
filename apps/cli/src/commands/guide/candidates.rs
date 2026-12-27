//! Itens em que cada skill de spec e de projeto pode atuar (SPEC-113, RF-05). Só leitura.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::guide::report::Report;
use crate::commands::plan;
use crate::commands::project::{self, scalar, ProjectState};
use crate::commands::project_state::read_state;
use crate::commands::spec::{markdown_files, Specs};
use crate::commands::task::is_spec_id;
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

const NOTHING_TO_DO: &str = "nada a fazer: informar o usuário e encerrar a skill";

const SPEC_SKILLS: [(&str, &str); 7] = [
    ("refine-spec", "rascunho em draft"),
    ("adjust-spec", "spec refined, approved ou planned"),
    ("approve-spec", "spec refined"),
    (
        "plan-tasks",
        "spec approved sem plano atual, ou planned para o plano de extensão",
    ),
    ("adjust-plan", "spec com plano atual"),
    ("approve-plan", "spec com plano atual"),
    ("finalize-spec", "spec implemented"),
];
const PROJECT_SKILLS: [(&str, &str); 4] = [
    ("decompose-project", "projeto draft"),
    ("adjust-project", "projeto proposed, approved ou clear"),
    ("approve-project", "projeto proposed"),
    (
        "refine-project",
        "projeto approved com spec filha em rascunho",
    ),
];
const ARCHIVED: &str = "archived";
const SPEC_STAGES: [&str; 7] = [
    "draft",
    "refined",
    "approved",
    "planned",
    "implemented",
    ARCHIVED,
    "cancelled",
];

/// Uma spec ou um projeto, com o status como está no arquivo e a etapa que ele representa.
#[derive(Debug, Clone)]
struct Item {
    id: String,
    title: String,
    status: String,
    stage: String,
    /// Spec: tem plano atual. Projeto: tem filha em rascunho.
    ready: bool,
}

pub(crate) fn archived_spec(specs: &Specs, spec_id: &str) -> Result<Option<PathBuf>> {
    let file = specs.harness.path("archive")?.join(spec_id).join("spec.md");
    Ok(file.is_file().then_some(file))
}

pub(crate) fn spec(harness: &Harness, skill: &str, id: Option<&str>) -> Result<Report> {
    let place = place_of(&SPEC_SKILLS, skill)?;
    let mut items = disk_items(harness)?;
    let Some(id) = id else {
        let accepted = items
            .into_values()
            .filter(|item| spec_accepts(skill, item, false));
        return Ok(listed(skill, &accepted.collect::<Vec<_>>()));
    };
    let item = match items.remove(id) {
        Some(item) => item,
        None => archived_item(harness, id)?,
    };
    if spec_accepts(skill, &item, true) {
        return Ok(listed(skill, &[item]));
    }
    Ok(refused(skill, place, &item, spec_skill_for(&item)))
}

pub(crate) fn project(harness: &Harness, skill: &str, id: Option<&str>) -> Result<Report> {
    let place = place_of(&PROJECT_SKILLS, skill)?;
    let specs = disk_items(harness)?;
    let Some(id) = id else {
        let mut accepted = Vec::new();
        for id in project::project_ids(harness) {
            let item = project_item(harness, &specs, &id)?;
            if project_accepts(skill, &item, false) {
                accepted.push(item);
            }
        }
        return Ok(listed(skill, &accepted));
    };
    let item = project_item(harness, &specs, id)?;
    if project_accepts(skill, &item, true) {
        return Ok(listed(skill, &[item]));
    }
    Ok(refused(skill, place, &item, project_skill_for(&item)))
}

fn place_of(skills: &[(&str, &'static str)], skill: &str) -> Result<&'static str> {
    if let Some((_, place)) = skills.iter().find(|(name, _)| *name == skill) {
        return Ok(place);
    }
    let names: Vec<&str> = skills.iter().map(|(name, _)| *name).collect();
    bail!("skill desconhecida: '{skill}'; use {}", names.join(", "))
}

fn spec_accepts(skill: &str, item: &Item, cited: bool) -> bool {
    let stage = item.stage.as_str();
    match skill {
        "refine-spec" => stage == "draft",
        "adjust-spec" => ["refined", "approved", "planned"].contains(&stage),
        "approve-spec" => stage == "refined",
        "plan-tasks" => (stage == "approved" && !item.ready) || (stage == "planned" && cited),
        "adjust-plan" | "approve-plan" => item.ready,
        "finalize-spec" => stage == "implemented",
        _ => false,
    }
}

fn spec_skill_for(item: &Item) -> Option<&'static str> {
    match item.stage.as_str() {
        "draft" => Some("refine-spec"),
        "refined" => Some("approve-spec"),
        "approved" if item.ready => Some("approve-plan"),
        "approved" => Some("plan-tasks"),
        "planned" => Some("adjust-spec"),
        "implemented" => Some("finalize-spec"),
        _ => None,
    }
}

fn project_accepts(skill: &str, item: &Item, cited: bool) -> bool {
    let stage = item.stage.as_str();
    match skill {
        "decompose-project" => stage == "draft",
        "adjust-project" => {
            stage == "proposed" || (cited && ["approved", "clear"].contains(&stage))
        }
        "approve-project" => stage == "proposed",
        "refine-project" => stage == "approved" && item.ready,
        _ => false,
    }
}

fn project_skill_for(item: &Item) -> Option<&'static str> {
    match item.stage.as_str() {
        "draft" => Some("decompose-project"),
        "proposed" => Some("approve-project"),
        "approved" if item.ready => Some("refine-project"),
        "approved" | "clear" => Some("adjust-project"),
        _ => None,
    }
}

/// Specs das pastas de rascunho e de refinadas, uma por ID: o rascunho ainda `draft` vale sobre a
/// refinada que não foi marcada, e nos demais casos vale a refinada.
fn disk_items(harness: &Harness) -> Result<BTreeMap<String, Item>> {
    let config = harness.config_file("specs.yml");
    let specs_dir = harness.path("specs")?;
    let mut items = BTreeMap::new();
    for file in markdown_files(&specs_dir.join(config_get(&config, "draft_dir")?)) {
        if let Some(item) = read_item(harness, Path::new(&file)) {
            items.insert(item.id.clone(), item);
        }
    }
    for file in markdown_files(&specs_dir.join(config_get(&config, "refined_dir")?)) {
        let Some(mut item) = read_item(harness, Path::new(&file)) else {
            continue;
        };
        if let Some(draft) = items.get(&item.id).filter(|draft| draft.stage == "draft") {
            item.status = draft.status.clone();
            item.stage = draft.stage.clone();
        }
        items.insert(item.id.clone(), item);
    }
    Ok(items)
}

/// A etapa de cada spec não arquivada, a mesma que decide os candidatos.
pub(crate) fn spec_stages(harness: &Harness) -> Result<BTreeMap<String, String>> {
    let items = disk_items(harness)?.into_values();
    Ok(items.map(|item| (item.id, item.stage)).collect())
}

/// O status de uma spec como está no arquivo e a etapa que decide o próximo passo.
#[derive(Debug, Clone)]
pub(crate) struct SpecState {
    pub(crate) status: String,
    pub(crate) stage: String,
}

/// O estado da spec, inclusive o de uma arquivada ou cancelada.
pub(crate) fn spec_state(harness: &Harness, spec_id: &str) -> Result<SpecState> {
    if !is_spec_id(spec_id) {
        bail!("ID de spec inválido: '{spec_id}'");
    }
    let Some(item) = disk_items(harness)?.remove(spec_id) else {
        return Ok(SpecState {
            status: archived_item(harness, spec_id)?.status,
            stage: ARCHIVED.to_string(),
        });
    };
    if !SPEC_STAGES.contains(&item.stage.as_str()) {
        bail!(
            "a spec {spec_id} está com status desconhecido: '{}'; corrija o front-matter com um dos status de config/specs.yml",
            item.status
        );
    }
    Ok(SpecState {
        status: item.status,
        stage: item.stage,
    })
}

fn read_item(harness: &Harness, file: &Path) -> Option<Item> {
    let value = |key: &str| frontmatter_get(file, key).map(|text| scalar(&text)).ok();
    let id = value("id").filter(|id| !id.is_empty())?;
    let status = value("status").unwrap_or_default();
    Some(Item {
        title: value("title").unwrap_or_default(),
        stage: stage_of(harness, &status),
        ready: has_current_plan(harness, &id),
        id,
        status,
    })
}

/// A chave de `status` em `config/specs.yml` cujo valor é o do arquivo.
fn stage_of(harness: &Harness, status: &str) -> String {
    let config = harness.config_file("specs.yml");
    SPEC_STAGES
        .into_iter()
        .find(|key| config_get(&config, &format!("status.{key}")).is_ok_and(|text| text == status))
        .unwrap_or(status)
        .to_string()
}

fn has_current_plan(harness: &Harness, spec_id: &str) -> bool {
    harness
        .path("plans")
        .is_ok_and(|plans| plans.join(format!("{spec_id}.md")).is_file())
        && !plan::plan_outdated(harness, spec_id)
}

fn archived_item(harness: &Harness, spec_id: &str) -> Result<Item> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let item = archived_spec(&specs, spec_id)?.and_then(|file| read_item(harness, &file));
    match item {
        Some(item) => Ok(item),
        None => bail!("spec {spec_id} não encontrada"),
    }
}

fn project_item(harness: &Harness, specs: &BTreeMap<String, Item>, id: &str) -> Result<Item> {
    let state = project_state(harness, id)?;
    let has_draft = project::children(harness, id)?.iter().any(|child| {
        specs
            .get(&child.id)
            .is_some_and(|spec| spec.stage == "draft")
    });
    Ok(Item {
        id: id.to_string(),
        title: state.title,
        stage: state.status.clone(),
        status: state.status,
        ready: has_draft,
    })
}

/// O estado do projeto, inclusive o de um arquivado.
pub(crate) fn project_state(harness: &Harness, id: &str) -> Result<ProjectState> {
    if !project::is_project_id(id) {
        bail!("ID de projeto inválido: '{id}'");
    }
    let state_file = |dir: PathBuf| dir.join(project::STATE_FILE);
    if state_file(project::project_dir(harness, id)).is_file() {
        return ProjectState::load(harness, id);
    }
    let archived = state_file(harness.path("archive")?.join(id));
    if archived.is_file() {
        return read_state(&archived);
    }
    bail!("projeto {id} não encontrado")
}

fn listed(skill: &str, items: &[Item]) -> Report {
    let report = match items {
        [] => Report::new("informar o usuário e encerrar a skill")
            .stopped(StopKind::User, format!("nenhum item serve para {skill}")),
        [item] => Report::new(format!("seguir a skill {skill} com {}", item.id)),
        many => Report::new(format!(
            "perguntar ao usuário qual usar e seguir a skill {skill}"
        ))
        .stopped(
            StopKind::User,
            format!("{} itens servem para {skill}", many.len()),
        ),
    };
    let report = with_fields(report, skill, items);
    if items.is_empty() {
        return report;
    }
    items.iter().fold(
        report.line(format!("Candidatos de {skill}:")),
        |report, item| report.line(format!("- {} ({}): {}", item.id, item.status, item.title)),
    )
}

fn refused(skill: &str, place: &str, item: &Item, right: Option<&str>) -> Report {
    let next = match right {
        Some(right) => format!("usar a skill {right} com {}", item.id),
        None => NOTHING_TO_DO.to_string(),
    };
    let reason = format!(
        "{} está com status '{}'; a skill {skill} atua em {place}",
        item.id, item.status
    );
    with_fields(Report::new(next), skill, &[]).stopped(StopKind::User, reason)
}

fn with_fields(report: Report, skill: &str, items: &[Item]) -> Report {
    let candidates: Vec<serde_json::Value> = items
        .iter()
        .map(|item| serde_json::json!({"id": item.id, "titulo": item.title, "status": item.status}))
        .collect();
    report.field("skill", skill).field("candidatos", candidates)
}
