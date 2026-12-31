use anyhow::Result;
use serde_json::json;

use super::outcome::{Exit, Outcome, StopKind, TaskResult};
use super::wave_plan::{self, OutKind, Row, WavePlan, SUBAGENT};
use crate::commands::task::{escape_pipes, Tasks};
use crate::harness::Harness;

const RESULT_READY: &str = "executável";
const RESULT_OUT: &str = "fora";
const QUEUE_FLAG: &str = " --fila";
const GROUP_PLACE: &str = "sessão, na ordem dos IDs";
const NEXT_START: &str = "executar os vostok task start da tabela e, em cada tarefa, seguir vostok task brief {spec} <TASK>";
const STOP_TO_DETAIL: &str = "nenhuma tarefa executável na onda {wave}: a detalhar {ids}";
const NEXT_TO_DETAIL: &str =
    "detalhar {ids} pela skill adjust-task; vostok task detail ready {spec} lista as prontas";
const STOP_TO_APPROVE: &str = "nenhuma tarefa executável na onda {wave}: aguardam aprovação {ids}";
const NEXT_TO_APPROVE: &str =
    "pedir ao usuário a aprovação de {ids} (vostok task approve approve {spec} {args})";
const STOP_WAITING: &str = "nenhuma tarefa executável na onda {wave}: esperam dependências";
const NEXT_WAITING: &str =
    "concluir as dependências abertas e rodar vostok task wave show {spec} {wave}";
const STOP_STORY: &str = "nenhuma tarefa executável na onda {wave}: a história não é a da vez";
const NEXT_STORY: &str = "vostok task wave show {spec}";
const NEXT_STARTED: &str =
    "seguir a execução das tarefas já iniciadas (vostok task brief {spec} {first}) e, com todas terminadas, vostok task wave close {spec} {wave}";
const NEXT_CLOSED_WAVE: &str = "onda {wave} concluída; vostok task wave show {spec} {next}";
const NEXT_CLOSED_ALL: &str =
    "todas as ondas da {spec} estão concluídas; pedir a finalização da spec (skill finalize-spec)";

pub(super) fn run(spec: &str, wave: Option<u32>, json: bool) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let plan = wave_plan::build(&tasks, spec, wave)?;
    emit(&plan, &outcome_of(&plan), json)
}

fn start_command(plan: &WavePlan, row: &Row) -> String {
    let base = format!(
        "vostok task start {} {} --model {}",
        plan.spec, row.id, row.model
    );
    if plan.place(&row.id) == SUBAGENT {
        format!("{base}{QUEUE_FLAG}")
    } else {
        base
    }
}

fn ids_of(plan: &WavePlan, kind: OutKind) -> Vec<&str> {
    plan.rows
        .iter()
        .filter(|row| row.out.as_ref().is_some_and(|out| out.kind == kind))
        .map(|row| row.id.as_str())
        .collect()
}

fn fill(template: &str, plan: &WavePlan, ids: &[&str]) -> String {
    template
        .replace("{spec}", &plan.spec)
        .replace("{wave}", &plan.wave.to_string())
        .replace("{ids}", &ids.join(", "))
        .replace("{args}", &ids.join(" "))
        .replace("{first}", ids.first().copied().unwrap_or_default())
}

fn task_results(plan: &WavePlan) -> Vec<TaskResult> {
    plan.rows
        .iter()
        .map(|row| TaskResult {
            id: row.id.clone(),
            status: row.status.clone(),
            result: if row.out.is_none() {
                RESULT_READY
            } else {
                RESULT_OUT
            }
            .to_string(),
            reason: row.out.as_ref().map(|out| out.reason.clone()),
            stop: None,
        })
        .collect()
}

fn stopped_outcome(plan: &WavePlan) -> Option<Outcome> {
    if let Some(accept) = &plan.accept {
        return Some(Outcome::new(&accept.next).stopped(StopKind::User, &accept.reason));
    }
    let has_started = !ids_of(plan, OutKind::Started).is_empty();
    let stops = [
        (
            OutKind::ToDetail,
            StopKind::Agent,
            STOP_TO_DETAIL,
            NEXT_TO_DETAIL,
        ),
        (
            OutKind::ToApprove,
            StopKind::User,
            STOP_TO_APPROVE,
            NEXT_TO_APPROVE,
        ),
        (
            OutKind::Waiting,
            StopKind::Agent,
            STOP_WAITING,
            NEXT_WAITING,
        ),
        (OutKind::Story, StopKind::Agent, STOP_STORY, NEXT_STORY),
    ];
    let shown = stops
        .into_iter()
        .filter(|(kind, ..)| *kind != OutKind::Story || !has_started);
    shown.into_iter().find_map(|(kind, who, reason, next)| {
        let ids = ids_of(plan, kind);
        (!ids.is_empty())
            .then(|| Outcome::new(fill(next, plan, &ids)).stopped(who, fill(reason, plan, &ids)))
    })
}

fn next_without_ready(plan: &WavePlan) -> String {
    let started = ids_of(plan, OutKind::Started);
    if !started.is_empty() {
        return fill(NEXT_STARTED, plan, &started);
    }
    match plan.next_wave {
        Some(next) => fill(NEXT_CLOSED_WAVE, plan, &[]).replace("{next}", &next.to_string()),
        None => fill(NEXT_CLOSED_ALL, plan, &[]),
    }
}

fn outcome_of(plan: &WavePlan) -> Outcome {
    let tasks = task_results(plan);
    if plan.ready().next().is_some() {
        return Outcome::new(fill(NEXT_START, plan, &[])).with_tasks(tasks);
    }
    match stopped_outcome(plan) {
        Some(outcome) => outcome.with_tasks(tasks),
        None => Outcome::new(next_without_ready(plan)).with_tasks(tasks),
    }
}

fn ready_table(plan: &WavePlan) -> String {
    let mut text = String::from(
        "| Tarefa | Título | Perfil | Modelo | Onde | Comando |\n|---|---|---|---|---|---|\n",
    );
    for row in plan.ready() {
        text.push_str(&format!(
            "| {} | {} | {} | {} | {} | `{}` |\n",
            row.id,
            escape_pipes(&row.title),
            row.profile,
            row.model,
            plan.place(&row.id),
            start_command(plan, row)
        ));
    }
    text
}

fn out_table(plan: &WavePlan) -> String {
    let mut text = String::from(
        "### Tarefas fora da execução\n\n| Tarefa | Status | Motivo |\n|---|---|---|\n",
    );
    for row in &plan.rows {
        if let Some(out) = &row.out {
            text.push_str(&format!(
                "| {} | {} | {} |\n",
                row.id, row.status, out.reason
            ));
        }
    }
    text
}

fn group_table(plan: &WavePlan) -> String {
    let mut text = String::from("### Grupos em sequência\n\n| Grupo | Tarefas | Arquivos em comum | Onde |\n|---|---|---|---|\n");
    for (index, group) in plan.groups.iter().enumerate() {
        let paths: Vec<String> = group.paths.iter().map(|path| format!("`{path}`")).collect();
        text.push_str(&format!(
            "| {} | {} | {} | {GROUP_PLACE} |\n",
            index + 1,
            group.tasks.join(", "),
            paths.join(", ")
        ));
    }
    text
}

fn render(plan: &WavePlan) -> String {
    let mut blocks = vec![format!("### Onda {} da {}\n", plan.wave, plan.spec)];
    if plan.ready().next().is_none() {
        blocks.push("Nenhuma tarefa executável.\n".to_string());
    } else {
        blocks.push(ready_table(plan));
    }
    if plan.rows.iter().any(|row| row.out.is_some()) {
        blocks.push(out_table(plan));
    }
    if !plan.groups.is_empty() {
        blocks.push(group_table(plan));
    }
    blocks.push(format!(
        "Subagentes ao mesmo tempo: {}\n",
        plan.max_subagents
    ));
    blocks.join("\n")
}

fn extra(plan: &WavePlan) -> serde_json::Value {
    let ready: Vec<_> = plan
        .ready()
        .map(|row| {
            json!({
                "id": row.id,
                "modelo": row.model,
                "onde": plan.place(&row.id),
                "comando": start_command(plan, row),
            })
        })
        .collect();
    let groups: Vec<_> = plan
        .groups
        .iter()
        .map(|group| json!({"tarefas": group.tasks, "arquivos": group.paths}))
        .collect();
    json!({
        "onda": plan.wave,
        "subagentes": plan.max_subagents,
        "executaveis": ready,
        "grupos": groups,
    })
}

fn emit(plan: &WavePlan, outcome: &Outcome, json: bool) -> Result<()> {
    if !json {
        println!("{}", render(plan));
        return outcome.finish(false);
    }
    let mut value = outcome.json();
    if let (Some(target), serde_json::Value::Object(more)) = (value.as_object_mut(), extra(plan)) {
        target.extend(more);
    }
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}
