//! Preparo por tarefa: os briefs do detalhamento e da revisão ligam o subagente às tarefas, e o custo é dividido entre elas (SPEC-123, RF-18 a RF-21).

use std::collections::BTreeMap;

use super::attribution::{add_into, has_id, share, tokens, Ids, ScopeState, Target};
use super::store::{MetricsFile, Pending, StageTotals};
use super::transcript::{Event, Usage};
use super::Weights;

pub const PREP_STAGE: &str = "preparo";
/// Chave do conjunto de preparo no `scope` do cursor.
pub const PREP_KEY: &str = "prep";
const DETAIL_BRIEF: [&str; 3] = ["task", "detail", "brief"];
const REVIEW_BRIEF: [&str; 3] = ["review", "brief", "task"];
const BRIEF_WORDS: usize = 3;
const SET_SEPARATOR: char = '+';
const TASK_SEPARATOR: char = '/';

/// Palavras do comando depois do primeiro `vostok`; sem `vostok`, nenhuma.
fn after_vostok(command: &str) -> Vec<&str> {
    let words = tokens(command);
    match words.iter().position(|word| *word == "vostok") {
        Some(start) => words[start + 1..].to_vec(),
        None => Vec::new(),
    }
}

/// Comando de brief do detalhamento de tarefa.
pub fn is_detail_brief(command: &str) -> bool {
    after_vostok(command).starts_with(&DETAIL_BRIEF)
}

/// Tarefas existentes citadas por um brief de detalhamento ou de revisão (RF-18, CB-08).
pub fn prep_tasks(command: &str, ids: &Ids) -> Vec<(String, String)> {
    let words = after_vostok(command);
    if !words.starts_with(&DETAIL_BRIEF) && !words.starts_with(&REVIEW_BRIEF) {
        return Vec::new();
    }
    let mut rest = words.into_iter().skip(BRIEF_WORDS);
    let Some(spec) = rest.next().filter(|word| has_id(word, &ids.spec_prefix)) else {
        return Vec::new();
    };
    rest.take_while(|word| has_id(word, &ids.task_prefix))
        .filter(|task| ids.task_exists(spec, task))
        .map(|task| (spec.to_string(), task.to_string()))
        .collect()
}

/// Texto do conjunto, como `SPEC-900/TASK-01+SPEC-900/TASK-02`.
fn join_set(set: &[(String, String)]) -> String {
    set.iter()
        .map(|(spec, task)| format!("{spec}{TASK_SEPARATOR}{task}"))
        .collect::<Vec<_>>()
        .join(&SET_SEPARATOR.to_string())
}

/// Conjunto lido do texto; item sem `/` é ignorado.
fn parse_set(text: &str) -> Vec<(String, String)> {
    text.split(SET_SEPARATOR)
        .filter_map(|item| item.split_once(TASK_SEPARATOR))
        .map(|(spec, task)| (spec.to_string(), task.to_string()))
        .collect()
}

/// Conjunto de preparo do subagente: o do cursor mais as tarefas dos briefs novos, sem repetir.
pub fn subagent_set(
    pairs: &[(String, String)],
    events: &[Event],
    ids: &Ids,
) -> Vec<(String, String)> {
    let saved = pairs
        .iter()
        .find(|(key, _)| key == PREP_KEY)
        .map(|(_, value)| parse_set(value))
        .unwrap_or_default();
    let mut set = saved;
    for event in events {
        let Event::Command(command) = event else {
            continue;
        };
        for pair in prep_tasks(command, ids) {
            if !set.contains(&pair) {
                set.push(pair);
            }
        }
    }
    set
}

/// Grava o conjunto no `scope` do cursor; conjunto vazio não deixa a chave.
pub fn write_set(pairs: &mut Vec<(String, String)>, set: &[(String, String)]) {
    pairs.retain(|(key, _)| key != PREP_KEY);
    if !set.is_empty() {
        pairs.push((PREP_KEY.to_string(), join_set(set)));
    }
}

/// Chave do acúmulo do conjunto antes da divisão entre as tarefas.
pub fn group_target(set: &[(String, String)]) -> Target {
    Target::Task {
        spec: String::new(),
        task: join_set(set),
    }
}

/// A chamada conta como preparo: subagente de brief ou tarefa na etapa de preparo (RF-21).
pub fn is_prep_call(scope: &ScopeState, set: &[(String, String)]) -> bool {
    !set.is_empty() || (scope.task.is_some() && scope.stage.as_deref() == Some(PREP_STAGE))
}

/// Soma a chamada à etapa de preparo do alvo.
pub fn mark(pending: &mut Pending, target: &Target, usage: &Usage, weights: &Weights) {
    let totals = pending
        .deltas
        .entry(target.clone())
        .or_default()
        .stages
        .entry(PREP_STAGE.to_string())
        .or_default();
    totals.calls += 1;
    totals.equivalent += weights.equivalent(usage);
}

/// Escopo do subagente sem brief: no preparo, só a spec da principal, para não cair na última tarefa
/// citada (RF-20).
pub fn inherited(main_scope: &ScopeState) -> ScopeState {
    if main_scope.stage.as_deref() != Some(PREP_STAGE) {
        return ScopeState {
            inherited: true,
            ..main_scope.clone()
        };
    }
    ScopeState {
        spec: main_scope.spec.clone(),
        stage: main_scope.stage.clone(),
        inherited: true,
        ..ScopeState::default()
    }
}

/// Divide cada acúmulo de preparo em partes iguais entre as tarefas do conjunto (RF-19, RN-04).
pub fn spread_preps(preps: &Pending, pending: &mut Pending) {
    for (target, delta) in &preps.deltas {
        let Target::Task { task, .. } = target else {
            continue;
        };
        let set = parse_set(task);
        let count = set.len() as u64;
        for (at, (spec, task)) in set.into_iter().enumerate() {
            let mut part = share(delta, at as u64, count);
            part.stages = split_stages(&delta.stages, at as u64, count);
            add_into(
                pending
                    .deltas
                    .entry(Target::Task { spec, task })
                    .or_default(),
                &part,
            );
        }
    }
}

/// Parte de cada etapa para a tarefa na posição `at`.
fn split_stages(
    stages: &BTreeMap<String, StageTotals>,
    at: u64,
    count: u64,
) -> BTreeMap<String, StageTotals> {
    stages
        .iter()
        .map(|(stage, totals)| {
            let part = StageTotals {
                calls: split(totals.calls, at, count),
                equivalent: split(totals.equivalent, at, count),
            };
            (stage.clone(), part)
        })
        .collect()
}

/// A mesma regra de `share` aplicada a um número só, para não duplicá-la.
fn split(total: u64, at: u64, count: u64) -> u64 {
    let whole = MetricsFile {
        calls: total,
        ..MetricsFile::default()
    };
    share(&whole, at, count).calls
}
