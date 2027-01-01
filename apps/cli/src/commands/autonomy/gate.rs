//! Escopo do aval de tarefa e de história nos portões e no `decision log` (SPEC-103, RF-19 a RF-21).

use anyhow::{bail, Result};

use super::level::Standing;
use super::record::Target;
use super::{level_story, scope, store};
use crate::commands::quick::{aval, task_ref};
use crate::commands::task::Tasks;
use crate::harness::Harness;

/// Itens que só são únicos dentro da spec.
const INSIDE_PREFIXES: [&str; 2] = ["TASK-", "STO-"];

/// Tarefas da spec com aval ativo, delas ou da história delas; erro de leitura sobe para o portão falhar fechado.
pub fn task_avals(harness: &Harness, spec: &str) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for name in scope::tasks_of(harness, spec) {
        let target = Target::Task {
            spec: spec.to_string(),
            task: name.clone(),
        };
        // Sem aval gravado na tarefa não há escopo a conferir, nem a spec a ler.
        if store::load(harness, &target)?.is_none() {
            continue;
        }
        if scope::effective_standing(harness, &target)? == Standing::Active {
            found.push(name);
        }
    }
    found.extend(level_story::covered_tasks(harness, spec)?);
    found.sort();
    found.dedup();
    Ok(found)
}

/// A própria spec está sob aval ativo; a avulsa não tem spec.
pub fn spec_covers(harness: &Harness, spec: &str) -> Result<bool> {
    if task_ref::is_quick_id(spec) {
        return Ok(false);
    }
    let standing = scope::effective_standing(harness, &Target::Spec(spec.to_string()))?;
    Ok(standing == Standing::Active)
}

/// Confere os itens do portão contra os avais de tarefa ativos da spec; sem `pedido`, recusa o primeiro
/// item fora, e com `pedido` registra as palavras do usuário no registro de cada item fora.
pub fn check_items(
    harness: &Harness,
    spec: &str,
    items: &[String],
    gate: &str,
    pedido: Option<&str>,
) -> Result<()> {
    // Sem aval de tarefa não há escopo a conferir; a spec só é lida quando há um.
    let avals = task_avals(harness, spec)?;
    if avals.is_empty() || spec_covers(harness, spec)? {
        return Ok(());
    }
    let outside: Vec<&String> = items.iter().filter(|item| !avals.contains(item)).collect();
    let Some(first) = outside.first() else {
        return Ok(());
    };
    let Some(pedido) = pedido else {
        bail!(
            "a {first} está fora do aval ativo da {} ({spec}); peça ao usuário e repita com --pedido \"<palavras do usuário>\"",
            avals.join(", ")
        );
    };
    for item in outside {
        record_pedido(harness, spec, item, gate, pedido)?;
    }
    Ok(())
}

fn record_pedido(
    harness: &Harness,
    spec: &str,
    item: &str,
    gate: &str,
    pedido: &str,
) -> Result<()> {
    let tasks = Tasks::new(harness.clone())?;
    let file = tasks.task_file(spec, item);
    tasks.append_record_row(&file, "pedido", "liberado", &format!("{gate}: {pedido}"))?;
    tasks.store_hash(&file)
}

fn item_target(harness: &Harness, spec: &str, item: &str) -> Result<Target> {
    let is_inside = |prefix: &&str| item.starts_with(*prefix);
    if INSIDE_PREFIXES.iter().any(is_inside) {
        return scope::resolve(harness, &format!("{spec}/{item}"));
    }
    scope::resolve(harness, item)
}

/// Escopo do `decision log`: sem item vale o aval da spec; com item, o aval da spec ou o do item.
pub fn decision_scope(
    harness: &Harness,
    spec: &str,
    item: Option<&str>,
    refused: &str,
) -> Result<()> {
    let Some(item) = item else {
        return aval::require_autonomy(harness, spec, refused);
    };
    let target = item_target(harness, spec, item)?;
    let belongs = match &target {
        Target::Spec(id) => id == spec,
        Target::Task { spec: owner, .. } | Target::Story { spec: owner, .. } => owner == spec,
        Target::Project(_) => false,
    };
    if !belongs {
        bail!("o item {item} não pertence à {spec}; {refused}");
    }
    if spec_covers(harness, spec)? {
        return aval::require_autonomy(harness, spec, refused);
    }
    let avals = task_avals(harness, spec)?;
    let is_covered = match &target {
        Target::Task { task, .. } => avals.contains(task),
        Target::Story { .. } => scope::effective_standing(harness, &target)? == Standing::Active,
        _ => false,
    };
    if is_covered {
        return Ok(());
    }
    if !avals.is_empty() {
        bail!(
            "o item {item} está fora do escopo do aval ativo de {}; {refused}",
            avals.join(", ")
        );
    }
    aval::require_autonomy(harness, spec, refused)
}
