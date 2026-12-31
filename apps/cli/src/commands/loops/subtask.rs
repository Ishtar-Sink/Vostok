//! Recusas seguidas da mesma subtarefa: acima do limite, quem decide é o usuário (SPEC-116, RF-13).

use super::{block_for, counter_key, limits, observe, Counters, Observation, Scope, Signal};
use super::{Target, STREAKS};
use crate::harness::Harness;

const SIGNAL: Signal = Signal::RepeatedSubtask;

/// Spec, tarefa e subtarefa; na avulsa, a spec é o próprio ID dela.
pub(crate) type Ids<'a> = (&'a str, &'a str, &'a str);

/// A repetição que passou do limite, com o bloco `## Voltas detectadas`.
pub(crate) struct Repeated {
    pub(crate) count: u32,
    pub(crate) limit: u32,
    pub(crate) block: String,
}

fn place(ids: Ids) -> (Scope, Target) {
    let (spec, task, subtask) = ids;
    let target = Target::Subtask(format!("{task}/{subtask}"));
    (Scope::Spec(spec.to_string()), target)
}

/// Conta a recusa; a definição é a assinatura, porque a prova trocada recomeça a contagem.
pub(crate) fn refused(harness: &Harness, ids: Ids, definition: &str) -> Option<Repeated> {
    let limit = limits(harness).limit(SIGNAL);
    if limit == 0 {
        return None;
    }
    let (scope, target) = place(ids);
    let mut counters = Counters::open(harness, &scope);
    let count = counters.streak(&counter_key(SIGNAL, &target), definition);
    counters.save();
    let observation = Observation {
        signal: SIGNAL,
        target,
        signature: definition.to_string(),
        count,
        detail: String::new(),
    };
    let volta = observe(harness, &scope, observation)?;
    let block = block_for(harness, &scope, &[volta]);
    Some(Repeated {
        count,
        limit,
        block,
    })
}

/// A subtarefa mudou de estado: a próxima recusa é a primeira de novo.
pub(crate) fn settled(harness: &Harness, ids: Ids) {
    let (scope, target) = place(ids);
    let key = counter_key(SIGNAL, &target);
    let mut counters = Counters::open(harness, &scope);
    let counted = counters.group(STREAKS);
    if counted.is_some_and(|streaks| streaks.contains_key(&key)) {
        counters.reset(&key);
        counters.save();
    }
}
