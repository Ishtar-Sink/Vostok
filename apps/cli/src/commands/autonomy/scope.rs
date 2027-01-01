//! Escopo do aval: o ID pedido, o aval pai, a atenuação e os avais filhos (SPEC-103, RF-02, RF-15 e RF-16).

use std::fs;

use anyhow::{anyhow, bail, Result};

use super::level::{self, Standing};
use super::record::{Level, Record, Target};
use super::{level_story, store};
use crate::commands::quick::task_ref;
use crate::commands::spec::{self, Specs};
use crate::commands::task_later::LIST_FILE;
use crate::commands::{project, task};
use crate::harness::Harness;
use crate::support::config_get;

const FORMS: &str = "PRJ-NNN, SPEC-NNN, SPEC-NNN/STO-NN, SPEC-NNN/TASK-NN ou TASK-NN";
const TASK_FORMS: &str = "o ID da tarefa, como SPEC-NNN/TASK-NN ou QT-NNN";
const SUBTASK_PREFIX: &str = "SUB-";

fn level_of(harness: &Harness, id: &str) -> Result<Level> {
    let hierarchy = project::hierarchy(harness);
    let found = hierarchy
        .level_of_id(id)
        .and_then(|level| Level::from_kind(&level.kind));
    found.ok_or_else(|| {
        let prefixes: Vec<&str> = hierarchy
            .levels
            .iter()
            .filter(|level| Level::from_kind(&level.kind).is_some())
            .map(|level| level.prefix.as_str())
            .collect();
        anyhow!(
            "o ID {id} não tem um prefixo aceito ({}); use {FORMS}",
            prefixes.join(", ")
        )
    })
}

/// Nomes das tarefas da spec, em ordem: as pastas de tarefa e os arquivos `TASK-NN.md`.
pub fn tasks_of(harness: &Harness, spec_id: &str) -> Vec<String> {
    task::init_layout(harness);
    if task_ref::is_quick_id(spec_id) {
        return vec![spec_id.to_string()];
    }
    let Ok(dir) = harness.path("tasks").map(|tasks| tasks.join(spec_id)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if task::is_task_folder(&path) {
                return Some(name);
            }
            let stem = name.strip_suffix(".md")?;
            (path.is_file() && name != LIST_FILE).then(|| stem.to_string())
        })
        .collect();
    names.sort();
    names
}

/// Donos possíveis de um aval de tarefa, em ordem: as specs com tarefas e as avulsas.
pub fn aval_owners(harness: &Harness) -> Vec<String> {
    let Ok(dir) = harness.path("tasks") else {
        return Vec::new();
    };
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// IDs das specs que têm pasta de tarefas, em ordem.
pub fn specs_with_tasks(harness: &Harness) -> Vec<String> {
    aval_owners(harness)
        .into_iter()
        .filter(|name| !task_ref::is_quick_id(name))
        .collect()
}

fn find_task(harness: &Harness, task_id: &str) -> Result<Target> {
    let owners: Vec<String> = specs_with_tasks(harness)
        .into_iter()
        .filter(|spec_id| {
            tasks_of(harness, spec_id)
                .iter()
                .any(|name| name == task_id)
        })
        .collect();
    match owners.as_slice() {
        [] => bail!("a tarefa {task_id} não foi encontrada em nenhuma spec"),
        [spec_id] => Ok(Target::Task {
            spec: spec_id.clone(),
            task: task_id.to_string(),
        }),
        _ => bail!(
            "a {task_id} existe em {}; use a forma SPEC-NNN/TASK-NN",
            owners.join(", ")
        ),
    }
}

fn compose(harness: &Harness, spec_id: &str, item_id: &str) -> Result<Target> {
    let levels = (level_of(harness, spec_id)?, level_of(harness, item_id)?);
    let (spec, item) = (spec_id.to_string(), item_id.to_string());
    match levels {
        (Level::Spec, Level::Task) => Ok(Target::Task { spec, task: item }),
        (Level::Spec, Level::Story) => Ok(Target::Story { spec, story: item }),
        _ => bail!("{spec_id}/{item_id} não é um ID aceito; use {FORMS}"),
    }
}

/// Recusa antes de ler o mapa de níveis: o arquivo antigo não tem o da subtarefa (RN-16).
fn refuse_subtask(text: &str) -> Result<()> {
    let (task, last) = match text.rsplit_once('/') {
        Some((task, last)) => (task, last),
        None => (TASK_FORMS, text),
    };
    if last.starts_with(SUBTASK_PREFIX) {
        bail!("o aval é da tarefa, não da subtarefa; use {task}");
    }
    Ok(())
}

/// Interpreta o ID pelo prefixo de `config/hierarchy.yml` e confere que o item existe.
pub fn resolve(harness: &Harness, text: &str) -> Result<Target> {
    let text = text.trim();
    refuse_subtask(text)?;
    let target = match text.split_once('/') {
        Some((spec_id, item_id)) => compose(harness, spec_id, item_id)?,
        None if task_ref::is_quick_id(text) => Target::Task {
            spec: text.to_string(),
            task: text.to_string(),
        },
        None => match level_of(harness, text)? {
            Level::Project => Target::Project(text.to_string()),
            Level::Spec => Target::Spec(text.to_string()),
            // `STO-NN` se repete em toda spec com histórias (CB-20).
            Level::Story => bail!("a história precisa da spec; use SPEC-NNN/{text}"),
            Level::Task => find_task(harness, text)?,
        },
    };
    level::current_status(harness, &target)?;
    Ok(target)
}

fn spec_exists(harness: &Harness, spec_id: &str) -> bool {
    project::spec_files(harness, spec_id).is_ok_and(|files| !files.is_empty())
}

/// O aval do item, só se o item existe e o aval está ativo.
fn active_record(harness: &Harness, target: &Target) -> Result<Option<Record>> {
    let exists = match target {
        Target::Project(id) => project::project_status(harness, id).is_some(),
        Target::Spec(id) => spec_exists(harness, id),
        Target::Task { .. } | Target::Story { .. } => true,
    };
    if !exists || level::standing(harness, target)? != Standing::Active {
        return Ok(None);
    }
    store::load(harness, target)
}

/// Aval pai ativo mais próximo: a história da tarefa, a spec e depois o projeto da spec.
pub fn parent(harness: &Harness, target: &Target) -> Result<Option<Record>> {
    let of_spec = |spec_id: &str| -> Result<Option<Record>> {
        match project::parent_of(harness, spec_id) {
            Some(project_id) => active_record(harness, &Target::Project(project_id)),
            None => Ok(None),
        }
    };
    let above = |spec_id: &str| -> Result<Option<Record>> {
        match active_record(harness, &Target::Spec(spec_id.to_string()))? {
            Some(record) => Ok(Some(record)),
            None => of_spec(spec_id),
        }
    };
    match target {
        Target::Project(_) => Ok(None),
        Target::Spec(id) => of_spec(id),
        Target::Story { spec, .. } => above(spec),
        Target::Task { spec, task } => match story_record(harness, spec, task)? {
            Some(record) => Ok(Some(record)),
            None => above(spec),
        },
    }
}

/// O aval ativo da história da tarefa.
fn story_record(harness: &Harness, spec: &str, task: &str) -> Result<Option<Record>> {
    match level_story::of_task(harness, spec, task) {
        Some(story) => active_record(harness, &story),
        None => Ok(None),
    }
}

fn position(cycle: &[String], status: &str) -> Result<usize> {
    cycle
        .iter()
        .position(|name| name == status)
        .ok_or_else(|| anyhow!("o status {status} está fora do ciclo da spec"))
}

fn is_inside(harness: &Harness, target: &Target, parent: &Target) -> bool {
    match (target, parent) {
        (Target::Task { spec, task }, Target::Story { .. }) => {
            level_story::of_task(harness, spec, task).as_ref() == Some(parent)
        }
        (Target::Task { spec, .. } | Target::Story { spec, .. }, Target::Spec(id)) => spec == id,
        (Target::Task { spec, .. } | Target::Story { spec, .. }, Target::Project(id))
        | (Target::Spec(spec), Target::Project(id)) => {
            project::parent_of(harness, spec).as_deref() == Some(id.as_str())
        }
        _ => false,
    }
}

/// Atenuação: o item fica dentro do pai e o `ate` não passa do que o pai alcança.
pub fn check_within(harness: &Harness, target: &Target, ate: &str, parent: &Record) -> Result<()> {
    let (id, parent_id) = (target.id(), parent.target.id());
    if !is_inside(harness, target, &parent.target) {
        bail!("{id} não está dentro de {parent_id}; o aval dele não pode ser dado sob esse pai");
    }
    // O aval da história só vai até o fim das tarefas, que é o destino mais longe de uma delas.
    if matches!(parent.target, Target::Story { .. }) {
        return Ok(());
    }
    let cycle = spec::lifecycle(&Specs {
        harness: harness.clone(),
    })?;
    let reach = position(&cycle, &parent.ate)?;
    let item = match target {
        Target::Task { .. } => Some("tarefa"),
        Target::Story { .. } => Some("história"),
        _ => None,
    };
    if let Some(item) = item {
        let planned = config_get(&harness.config_file("specs.yml"), "status.planned")?;
        if reach <= position(&cycle, &planned)? {
            bail!(
                "o aval de {parent_id} vai só até {}; a {item} {id} só roda com a spec em {planned}, então o aval pai precisa passar de {planned}",
                parent.ate
            );
        }
        return Ok(());
    }
    if position(&cycle, ate)? > reach {
        bail!(
            "o aval de {parent_id} vai só até {}; a {id} não pode ir além (--ate {ate})",
            parent.ate
        );
    }
    Ok(())
}

/// Estado do aval do item; com `Active`, o aval pai gravado também precisa estar ativo.
pub fn effective_standing(harness: &Harness, target: &Target) -> Result<Standing> {
    let standing = level::standing(harness, target)?;
    if standing != Standing::Active {
        return Ok(standing);
    }
    let Some(record) = store::load(harness, target)? else {
        return Ok(Standing::Missing);
    };
    match record.pai {
        Some(parent_id) => effective_standing(harness, &resolve(harness, &parent_id)?),
        None => Ok(standing),
    }
}

fn open_child(record: &Record, parents: &[&str]) -> bool {
    !record.is_revoked()
        && record
            .pai
            .as_deref()
            .is_some_and(|pai| parents.contains(&pai))
}

/// Os avais das histórias e das tarefas da spec; o da tarefa pode ter a história como pai.
fn collect_inside(
    harness: &Harness,
    spec_id: &str,
    parents: &[&str],
    found: &mut Vec<Record>,
) -> Result<()> {
    let mut stories = Vec::new();
    for target in level_story::targets(harness, spec_id) {
        let record = store::load(harness, &target)?;
        stories.extend(record.filter(|record| open_child(record, parents)));
    }
    let ids: Vec<String> = stories.iter().map(|record| record.target.id()).collect();
    found.extend(stories);
    let parents: Vec<&str> = parents
        .iter()
        .copied()
        .chain(ids.iter().map(String::as_str))
        .collect();
    collect_tasks(harness, spec_id, &parents, found)
}

fn collect_tasks(
    harness: &Harness,
    spec_id: &str,
    parents: &[&str],
    found: &mut Vec<Record>,
) -> Result<()> {
    for name in tasks_of(harness, spec_id) {
        let target = Target::Task {
            spec: spec_id.to_string(),
            task: name,
        };
        found.extend(store::load(harness, &target)?.filter(|record| open_child(record, parents)));
    }
    Ok(())
}

/// Avais não revogados criados a partir do item, recursivamente.
pub fn descendants(harness: &Harness, target: &Target) -> Result<Vec<Record>> {
    let id = target.id();
    let mut found = Vec::new();
    match target {
        Target::Task { .. } => {}
        Target::Story { spec, .. } => collect_tasks(harness, spec, &[&id], &mut found)?,
        Target::Spec(spec_id) => collect_inside(harness, spec_id, &[&id], &mut found)?,
        Target::Project(project_id) => {
            for child in project::children(harness, project_id)? {
                let record = store::load(harness, &Target::Spec(child.id.clone()))?;
                found.extend(record.filter(|record| open_child(record, &[&id])));
                collect_inside(harness, &child.id, &[&id, &child.id], &mut found)?;
            }
        }
    }
    Ok(found)
}
