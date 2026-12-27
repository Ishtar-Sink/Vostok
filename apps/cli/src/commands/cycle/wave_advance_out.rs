//! Saída do `task wave advance`: tabelas, decisões do usuário, `--json` e código de saída (SPEC-111, RF-06 e RF-10).

use anyhow::Result;
use serde_json::json;

use super::advance::Run;
use super::advance_steps::{criteria_lines, Call};
use super::outcome::{Exit, Outcome, StopKind, TaskResult};
use super::wave_advance::{Advancing, Item};
use super::wave_close_out::{STOP_AGENT, STOP_USER};
use crate::commands::task::{escape_pipes, Tasks};

const HEADER: &str = "### Avanço da onda {wave} da {spec}";
const DECISIONS_HEADER: &str = "### Decisões do usuário";
const NO_REASON: &str = "-";
const NEXT_AGENT: &str = "{next}; depois, vostok task wave advance {spec} {wave}";
const NEXT_USER: &str = "pedir ao usuário as decisões de {ids} (tabela Decisões do usuário); depois, vostok task wave advance {spec} {wave}";
const NEXT_COMMIT: &str = "vostok task commit propose {spec} --onda {wave}";

fn fill(template: &str, advancing: &Advancing, ids: &[&str]) -> String {
    template
        .replace("{spec}", &advancing.spec)
        .replace("{wave}", &advancing.wave.to_string())
        .replace("{ids}", &ids.join(", "))
}

fn stopped_items(advancing: &Advancing, kind: StopKind) -> impl Iterator<Item = &Item> {
    advancing
        .items
        .iter()
        .filter(move |item| item.advanced.task.stop == Some(kind))
}

fn stopped_ids(advancing: &Advancing, kind: StopKind) -> Vec<&str> {
    stopped_items(advancing, kind)
        .map(|item| item.advanced.task.id.as_str())
        .collect()
}

fn next_of(advancing: &Advancing) -> String {
    if let Some(item) = stopped_items(advancing, StopKind::Agent).next() {
        return fill(NEXT_AGENT, advancing, &[]).replace("{next}", &item.advanced.next);
    }
    let users = stopped_ids(advancing, StopKind::User);
    if !users.is_empty() {
        return fill(NEXT_USER, advancing, &users);
    }
    fill(NEXT_COMMIT, advancing, &[])
}

fn outcome_of(advancing: &Advancing) -> Outcome {
    let tasks: Vec<TaskResult> = advancing
        .items
        .iter()
        .map(|item| item.advanced.task.clone())
        .collect();
    let outcome = Outcome::new(next_of(advancing)).with_tasks(tasks);
    let agents = stopped_ids(advancing, StopKind::Agent);
    if !agents.is_empty() {
        return outcome.stopped(StopKind::Agent, fill(STOP_AGENT, advancing, &agents));
    }
    let users = stopped_ids(advancing, StopKind::User);
    if !users.is_empty() {
        return outcome.stopped(StopKind::User, fill(STOP_USER, advancing, &users));
    }
    outcome
}

fn task_table(advancing: &Advancing) -> String {
    let mut text = String::from("| Tarefa | Status | Resultado | Motivo |\n|---|---|---|---|\n");
    for item in &advancing.items {
        let task = &item.advanced.task;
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

fn decisions_table(advancing: &Advancing) -> String {
    let mut text = format!("{DECISIONS_HEADER}\n\n| Tarefa | Decisão | Próximo |\n|---|---|---|\n");
    for item in stopped_items(advancing, StopKind::User) {
        let task = &item.advanced.task;
        let reason = escape_pipes(task.reason.as_deref().unwrap_or(NO_REASON));
        let next = escape_pipes(&item.advanced.next);
        text.push_str(&format!("| {} | {reason} | {next} |\n", task.id));
    }
    text
}

fn criteria_block(tasks: &Tasks, run: &Run, advancing: &Advancing, item: &Item) -> String {
    let call = Call {
        tasks,
        spec: &advancing.spec,
        task: &item.advanced.task.id,
        file: &item.file,
        run,
    };
    let mut text = criteria_lines(&call, &item.advanced.criteria).join("\n");
    text.push('\n');
    text
}

fn notices(advancing: &Advancing) -> Vec<&str> {
    let items = advancing.items.iter();
    items
        .filter_map(|item| item.advanced.notice.as_deref())
        .collect()
}

fn render(tasks: &Tasks, run: &Run, advancing: &Advancing) -> String {
    let mut blocks = vec![
        format!("{}\n", fill(HEADER, advancing, &[])),
        task_table(advancing),
    ];
    let notices = notices(advancing);
    if !notices.is_empty() {
        blocks.push(format!("{}\n", notices.join("\n")));
    }
    if stopped_items(advancing, StopKind::User).next().is_some() {
        blocks.push(decisions_table(advancing));
    }
    for item in &advancing.items {
        if !item.advanced.criteria.is_empty() {
            blocks.push(criteria_block(tasks, run, advancing, item));
        }
    }
    blocks.join("\n")
}

fn extra(advancing: &Advancing) -> serde_json::Value {
    let decisions: Vec<_> = stopped_items(advancing, StopKind::User)
        .map(|item| {
            json!({
                "tarefa": item.advanced.task.id,
                "motivo": item.advanced.task.reason,
                "proximo": item.advanced.next,
            })
        })
        .collect();
    let criteria: Vec<_> = advancing
        .items
        .iter()
        .flat_map(|item| {
            item.advanced.criteria.iter().map(|criterion| {
                json!({
                    "tarefa": item.advanced.task.id,
                    "numero": criterion.number,
                    "ligado": criterion.linked,
                    "motivo": criterion.reason,
                })
            })
        })
        .collect();
    let mut value = json!({"onda": advancing.wave, "decisoes": decisions, "criterios": criteria});
    let notices = notices(advancing);
    if !notices.is_empty() {
        value["avisos"] = json!(notices);
    }
    value
}

pub(super) fn emit(tasks: &Tasks, run: &Run, advancing: &Advancing, json: bool) -> Result<()> {
    let outcome = outcome_of(advancing);
    if !json {
        println!("{}", render(tasks, run, advancing));
        return outcome.finish(false);
    }
    let mut value = outcome.json();
    if let (Some(target), serde_json::Value::Object(more)) =
        (value.as_object_mut(), extra(advancing))
    {
        target.extend(more);
    }
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}
