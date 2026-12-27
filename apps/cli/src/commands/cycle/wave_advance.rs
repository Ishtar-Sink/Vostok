//! `vostok task wave advance`: finaliza num só pedido as tarefas prontas da onda (SPEC-111, RF-04 a RF-06).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::advance::{self, Advanced, Run};
use super::batch_plan::dependency_order;
use super::outcome::{StopKind, TaskResult};
use super::wave_advance_out;
use super::wave_plan::{self, Row, WavePlan};
use crate::commands::task::{id_list, status_of, Tasks};
use crate::harness::Harness;

const RESULT_OUT: &str = "fora";
const RESULT_ERROR: &str = "erro";
const REASON_WAITING: &str = "espera {ids}";
const REASON_CYCLE: &str = "depends_on ou closes_after em ciclo: {ids}";
const NEXT_CYCLE: &str =
    "desfazer o ciclo de depends_on e closes_after entre {ids} pela skill adjust-plan";
const NEXT_ERROR: &str = "resolver o erro de {task} e rodar vostok task advance {spec} {task}";

pub(super) struct Item {
    pub file: PathBuf,
    pub advanced: Advanced,
}

pub(super) struct Advancing {
    pub spec: String,
    pub wave: usize,
    pub items: Vec<Item>,
}

/// Linha da tabela de uma tarefa que não passou pelo `advance`.
fn left_out(
    id: &str,
    file: PathBuf,
    result: &str,
    reason: String,
    stop: Option<(StopKind, String)>,
) -> Item {
    let (kind, next) = match stop {
        Some((kind, next)) => (Some(kind), next),
        None => (None, String::new()),
    };
    let task = TaskResult {
        id: id.to_string(),
        status: status_of(&file),
        result: result.to_string(),
        reason: Some(reason),
        stop: kind,
    };
    Item {
        file,
        advanced: Advanced {
            task,
            next,
            criteria: Vec::new(),
            notice: None,
        },
    }
}

/// Esperas da tarefa (`depends_on` e depois `closes_after`) que estão entre as abertas da onda.
fn waits_of(file: &Path, open: &[String]) -> Vec<String> {
    let mut waits: Vec<String> = Vec::new();
    for id in id_list(file, "depends_on")
        .into_iter()
        .chain(id_list(file, "closes_after"))
    {
        if open.contains(&id) && !waits.contains(&id) {
            waits.push(id);
        }
    }
    waits
}

/// Tarefa da onda a avançar, com o arquivo e as esperas abertas.
struct Open {
    id: String,
    file: PathBuf,
    waits: Vec<String>,
}

/// Avança uma tarefa cujas esperas fecharam; erro vira parada do agente.
fn advance_one(tasks: &Tasks, spec: &str, open: Open, run: &Run) -> Item {
    match advance::advance(tasks, spec, &open.id, run) {
        Ok(advanced) => Item {
            file: open.file,
            advanced,
        },
        Err(error) => {
            let next = NEXT_ERROR
                .replace("{spec}", spec)
                .replace("{task}", &open.id);
            let reason = format!("{error:#}");
            let stop = Some((StopKind::Agent, next));
            left_out(&open.id, open.file, RESULT_ERROR, reason, stop)
        }
    }
}

/// Avança na ordem das esperas e deixa de fora quem espera uma tarefa que não fechou nesta chamada.
fn advance_ordered(tasks: &Tasks, spec: &str, ordered: Vec<Open>, run: &Run) -> Vec<Item> {
    let mut unclosed: BTreeMap<String, String> = BTreeMap::new();
    let mut items = Vec::new();
    for open in ordered {
        let blocking: Vec<String> = open
            .waits
            .iter()
            .filter_map(|id| unclosed.get(id).map(|status| format!("{id} ({status})")))
            .collect();
        let id = open.id.clone();
        let item = if blocking.is_empty() {
            advance_one(tasks, spec, open, run)
        } else {
            let reason = REASON_WAITING.replace("{ids}", &blocking.join(", "));
            left_out(&open.id, open.file, RESULT_OUT, reason, None)
        };
        let status = item.advanced.task.status.clone();
        if !tasks.status.closed(&status) || item.advanced.task.result == RESULT_ERROR {
            unclosed.insert(id, status);
        }
        items.push(item);
    }
    items
}

fn closed_item(tasks: &Tasks, spec: &str, row: &Row) -> Result<Item> {
    let file = tasks.find_task(spec, &row.id)?;
    let reason = row
        .out
        .as_ref()
        .map_or_else(|| row.status.clone(), |out| out.reason.clone());
    Ok(left_out(&row.id, file, RESULT_OUT, reason, None))
}

fn advance_wave(tasks: &Tasks, plan: &WavePlan, run: &Run) -> Result<Vec<Item>> {
    let spec = plan.spec.as_str();
    let mut rows: Vec<&Row> = plan.rows.iter().collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let (closed, open): (Vec<&Row>, Vec<&Row>) = rows
        .into_iter()
        .partition(|row| tasks.status.closed(&row.status));
    let open_ids: Vec<String> = open.iter().map(|row| row.id.clone()).collect();
    let mut by_id: BTreeMap<String, Open> = BTreeMap::new();
    let mut graph = Vec::new();
    for row in open {
        let file = tasks.find_task(spec, &row.id)?;
        let waits = waits_of(&file, &open_ids);
        graph.push((row.id.clone(), waits.clone()));
        by_id.insert(
            row.id.clone(),
            Open {
                id: row.id.clone(),
                file,
                waits,
            },
        );
    }
    let (ordered, cycle) = dependency_order(&graph);
    let ordered: Vec<Open> = ordered.iter().filter_map(|id| by_id.remove(id)).collect();
    let mut items = advance_ordered(tasks, spec, ordered, run);
    let joined = cycle.join(", ");
    for id in &cycle {
        let Some(open) = by_id.remove(id) else {
            continue;
        };
        let reason = REASON_CYCLE.replace("{ids}", &joined);
        let stop = Some((StopKind::Agent, NEXT_CYCLE.replace("{ids}", &joined)));
        items.push(left_out(id, open.file, RESULT_OUT, reason, stop));
    }
    for row in closed {
        items.push(closed_item(tasks, spec, row)?);
    }
    Ok(items)
}

/// Tarefas da onda que o comando vai finalizar, para o portão do aval (RN-02).
pub(crate) fn finalizing_ids(harness: &Harness, spec: &str, wave: u32) -> Vec<String> {
    let Ok(tasks) = Tasks::new(harness.clone()) else {
        return Vec::new();
    };
    let Ok(plan) = wave_plan::build(&tasks, spec, Some(wave)) else {
        return Vec::new();
    };
    plan.rows
        .iter()
        .filter(|row| {
            tasks
                .find_task(spec, &row.id)
                .is_ok_and(|file| advance::finalizing(&tasks, &file))
        })
        .map(|row| row.id.clone())
        .collect()
}

/// Onda da tarefa, a gravada ou a calculada pelas dependências.
pub(crate) fn wave_of(tasks: &Tasks, spec: &str, task: &str) -> Result<u32> {
    let wave = wave_plan::wave_of_task(tasks, spec, task)?;
    u32::try_from(wave).with_context(|| format!("onda inválida em {task}: {wave}"))
}

/// Avança a onda como o `task wave advance` e devolve os resultados, sem imprimir.
pub(crate) fn advance_all(
    tasks: &Tasks,
    spec: &str,
    wave: u32,
    run: &Run,
) -> Result<Vec<Advanced>> {
    let plan = wave_plan::build(tasks, spec, Some(wave))?;
    let items = advance_wave(tasks, &plan, run)?;
    Ok(items.into_iter().map(|item| item.advanced).collect())
}

pub(super) fn run(spec: &str, wave: u32, json: bool) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let plan = wave_plan::build(&tasks, spec, Some(wave))?;
    let run = Run {
        relay: false,
        pedido: advance::pedido_of_process(),
        blocks: RefCell::default(),
    };
    let items = advance_wave(&tasks, &plan, &run)?;
    let advancing = Advancing {
        spec: plan.spec.clone(),
        wave: plan.wave,
        items,
    };
    wave_advance_out::emit(&tasks, &run, &advancing, json)
}
