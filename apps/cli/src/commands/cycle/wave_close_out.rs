//! Saída do `task wave close`: tabelas, `--json` e código de saída (SPEC-111, RF-09 e RF-10).

use anyhow::Result;
use serde_json::json;

use super::outcome::{Exit, Outcome, StopKind, TaskResult};
use super::wave_close::{Closing, Item, Verdict};
use crate::commands::review_code::Pending;
use crate::commands::task::escape_pipes;

const RESULT_OUT: &str = "fora";
const RESULT_STOPPED: &str = "parou";
const RESULT_OK: &str = "ok";
const NO_REASON: &str = "-";
pub(super) const STOP_AGENT: &str = "onda {wave}: trabalho do agente em {ids}";
pub(super) const STOP_USER: &str = "onda {wave}: decisão do usuário em {ids}";
const STOP_NONE_RUNNING: &str = "nenhuma tarefa da onda {wave} está em execução";
const NEXT_NONE_RUNNING: &str = "iniciar as tarefas da onda (vostok task wave show {spec} {wave})";
const NEXT_FIX: &str = "corrigir o que a verificação de {ids} apontou (vostok task check {spec} <TASK>) e rodar de novo vostok task wave close {spec} {wave}";
const NEXT_REVIEW: &str = "{next}; depois, vostok task wave close {spec} {wave}";
const NEXT_PERSONAS: &str = "disparar as personas after_check da tabela (vostok review brief diff {spec} <TASK> --persona <nome> --rodada 1) e seguir a skill execute-task";
const NEXT_CONFIRM: &str =
    "pedir ao usuário a conferência das evidências de {ids} (vostok task reviews {spec})";
const NEXT_FINISH: &str =
    "pedir ao usuário a finalização de {ids} (vostok task wave advance {spec} {wave})";
const REASON_CHECK: &str = "verificação falhou; ver vostok task check {spec} {task}";
const REASON_EVIDENCE: &str =
    "evidências antecipadas com erro; ver vostok task evidence {spec} {task} --antecipada";
const REASON_REVIEW: &str = "revisão do código: {reason}";
const REASON_PERSONAS: &str = "personas after_check a disparar: {names}";
const REASON_PENDING: &str = "evidências a conferir: {ids}";

fn fill(template: &str, closing: &Closing, ids: &[&str]) -> String {
    template
        .replace("{spec}", &closing.spec)
        .replace("{wave}", &closing.wave.to_string())
        .replace("{ids}", &ids.join(", "))
}

fn fill_task(template: &str, closing: &Closing, item: &Item) -> String {
    fill(template, closing, &[]).replace("{task}", &item.id)
}

fn generated_reason(closing: &Closing, item: &Item) -> Option<String> {
    let mut parts = Vec::new();
    if !item.personas.is_empty() {
        let names: Vec<&str> = item.personas.iter().map(|p| p.name.as_str()).collect();
        parts.push(REASON_PERSONAS.replace("{names}", &names.join(", ")));
    }
    if !item.pending.is_empty() {
        let ids: Vec<&str> = item.pending.iter().map(String::as_str).collect();
        parts.push(fill(REASON_PENDING, closing, &ids));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

fn reason_of(closing: &Closing, item: &Item) -> Option<String> {
    match &item.verdict {
        Verdict::Outside(text) => Some(text.clone()),
        Verdict::CheckFailed => Some(fill_task(REASON_CHECK, closing, item)),
        Verdict::EvidenceFailed => Some(fill_task(REASON_EVIDENCE, closing, item)),
        Verdict::ReviewPending(pending) => Some(REASON_REVIEW.replace("{reason}", &pending.reason)),
        Verdict::Generated => generated_reason(closing, item),
    }
}

fn stop_of(item: &Item) -> Option<StopKind> {
    match &item.verdict {
        Verdict::CheckFailed | Verdict::EvidenceFailed => Some(StopKind::Agent),
        Verdict::ReviewPending(pending) if pending.is_for_user() => Some(StopKind::User),
        Verdict::ReviewPending(_) => Some(StopKind::Agent),
        Verdict::Generated if !item.personas.is_empty() => Some(StopKind::Agent),
        Verdict::Generated if !item.pending.is_empty() => Some(StopKind::User),
        _ => None,
    }
}

fn results(closing: &Closing) -> Vec<TaskResult> {
    closing
        .items
        .iter()
        .map(|item| {
            let stop = stop_of(item);
            let result = match (&item.verdict, stop) {
                (Verdict::Outside(_), _) => RESULT_OUT,
                (_, Some(_)) => RESULT_STOPPED,
                _ => RESULT_OK,
            };
            TaskResult {
                id: item.id.clone(),
                status: item.status.clone(),
                result: result.to_string(),
                reason: reason_of(closing, item),
                stop,
            }
        })
        .collect()
}

fn ids_where(closing: &Closing, keep: impl Fn(&Item) -> bool) -> Vec<&str> {
    closing
        .items
        .iter()
        .filter(|item| keep(item))
        .map(|item| item.id.as_str())
        .collect()
}

/// Pendência da revisão do código que abre o próximo passo: a do agente vem antes da do usuário.
fn next_review(closing: &Closing) -> Option<&Pending> {
    let pending: Vec<&Pending> = closing
        .items
        .iter()
        .filter_map(|item| match &item.verdict {
            Verdict::ReviewPending(pending) => Some(pending),
            _ => None,
        })
        .collect();
    let of_agent = pending.iter().find(|pending| !pending.is_for_user());
    of_agent.or(pending.first()).copied()
}

fn next_step(closing: &Closing) -> String {
    let failed = ids_where(closing, |item| {
        matches!(item.verdict, Verdict::CheckFailed | Verdict::EvidenceFailed)
    });
    if !failed.is_empty() {
        return fill(NEXT_FIX, closing, &failed).replace("<TASK>", failed[0]);
    }
    if let Some(pending) = next_review(closing) {
        return fill(NEXT_REVIEW, closing, &[]).replace("{next}", &pending.next);
    }
    if closing.items.iter().any(|item| !item.personas.is_empty()) {
        return fill(NEXT_PERSONAS, closing, &[]);
    }
    let pending = ids_where(closing, |item| !item.pending.is_empty());
    if !pending.is_empty() {
        return fill(NEXT_CONFIRM, closing, &pending);
    }
    let running: Vec<&str> = closing.running().map(|item| item.id.as_str()).collect();
    fill(NEXT_FINISH, closing, &running)
}

fn stopped(outcome: Outcome, closing: &Closing) -> Outcome {
    for (kind, template) in [(StopKind::Agent, STOP_AGENT), (StopKind::User, STOP_USER)] {
        let ids = ids_where(closing, |item| stop_of(item) == Some(kind));
        if !ids.is_empty() {
            return outcome.stopped(kind, fill(template, closing, &ids));
        }
    }
    outcome
}

fn outcome_of(closing: &Closing) -> Outcome {
    if closing.running().next().is_none() {
        return Outcome::new(fill(NEXT_NONE_RUNNING, closing, &[]))
            .stopped(StopKind::Agent, fill(STOP_NONE_RUNNING, closing, &[]))
            .with_tasks(results(closing));
    }
    stopped(Outcome::new(next_step(closing)), closing).with_tasks(results(closing))
}

fn task_table(closing: &Closing) -> String {
    let mut text = String::from("| Tarefa | Status | Resultado | Motivo |\n|---|---|---|---|\n");
    for task in results(closing) {
        let reason = task
            .reason
            .as_deref()
            .map_or(NO_REASON.to_string(), escape_pipes);
        text.push_str(&format!(
            "| {} | {} | {} | {reason} |\n",
            task.id, task.status, task.result
        ));
    }
    text
}

fn persona_table(closing: &Closing) -> String {
    let mut text = String::from(
        "### Personas after_check a disparar\n\n| Tarefa | Persona | Bloqueia |\n|---|---|---|\n",
    );
    for item in &closing.items {
        for persona in &item.personas {
            let blocks = if persona.blocks { "sim" } else { "não" };
            text.push_str(&format!("| {} | {} | {blocks} |\n", item.id, persona.name));
        }
    }
    text
}

fn notices(closing: &Closing) -> Vec<&str> {
    let items = closing.items.iter();
    items.filter_map(|item| item.notice.as_deref()).collect()
}

fn render(closing: &Closing) -> String {
    let mut blocks = vec![
        format!(
            "### Fechamento da onda {} da {}\n",
            closing.wave, closing.spec
        ),
        task_table(closing),
    ];
    let notices = notices(closing);
    if !notices.is_empty() {
        blocks.push(format!("{}\n", notices.join("\n")));
    }
    if closing.items.iter().any(|item| !item.personas.is_empty()) {
        blocks.push(persona_table(closing));
    }
    blocks.join("\n")
}

fn extra(closing: &Closing) -> serde_json::Value {
    let personas: Vec<_> = closing
        .items
        .iter()
        .flat_map(|item| {
            item.personas.iter().map(|persona| {
                json!({"tarefa": item.id, "persona": persona.name, "bloqueia": persona.blocks})
            })
        })
        .collect();
    let mut value = json!({"onda": closing.wave, "personas": personas});
    let notices = notices(closing);
    if !notices.is_empty() {
        value["avisos"] = json!(notices);
    }
    value
}

pub(super) fn emit(closing: &Closing, json: bool) -> Result<()> {
    let outcome = outcome_of(closing);
    if !json {
        println!("{}", render(closing));
        return outcome.finish(false);
    }
    let mut value = outcome.json();
    if let (Some(target), serde_json::Value::Object(more)) = (value.as_object_mut(), extra(closing))
    {
        target.extend(more);
    }
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}
