//! Registro da decisão do `vostok conduct run`, antes de cada portão (SPEC-112, RF-09).

use std::fs;

use anyhow::{bail, Result};

use super::gate::decision_scope;
use super::record::Target;
use super::run_gates::Context;
use crate::commands::decision::{append_row, cell, decisions_path, row_parts};
use crate::commands::decision_config::required_checks;
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::spec::{decisions_count, max_decisions};
use crate::support::markdown_table_rows;

/// Checagens que o comando comprova; qualquer outra exigida pelo projeto recusa o portão.
const PROVEN_CHECKS: [&str; 6] = ["C1", "C2", "C3", "C4", "C5", "C6"];
/// Etapas que podem ser repetidas depois de uma falha, sem gastar de novo o limite de decisões.
const RETRIED_GATES: [&str; 2] = ["finish-task", "approve-commit"];
const REFUSED: &str = "a decisão não foi registrada";
const ORIGIN: &str = "vostok conduct run";

/// O portão a registrar; `title` é a decisão sem a lista das tarefas.
pub(super) struct Decision<'a> {
    pub spec: &'a str,
    pub gate: &'a str,
    pub title: String,
    pub ids: &'a [String],
}

/// Confere o aval e as checagens e grava a linha; o erro é a recusa do portão.
pub(super) fn record(context: &Context, decision: &Decision) -> Result<()> {
    let harness = context.harness;
    let item = match context.target {
        Target::Task { task, .. } if !is_quick_id(task) => Some(task.as_str()),
        Target::Story { story, .. } => Some(story.as_str()),
        _ => None,
    };
    decision_scope(harness, decision.spec, item, REFUSED)?;
    let prepared = prepare(context, decision)?;
    if prepared.recorded {
        return Ok(());
    }
    append(context, decision, item, &prepared)
}

/// Registro do commit com o aval já terminado no destino, que o `decision_scope` recusaria (RN-02).
pub(super) fn record_after_end(context: &Context, decision: &Decision) -> Result<()> {
    let prepared = prepare(context, decision)?;
    if prepared.recorded {
        return Ok(());
    }
    let limit = max_decisions(context.harness)?;
    if limit > 0 && decisions_count(context.harness, decision.spec, context.since) as u64 >= limit {
        bail!("o aval atingiu o limite de {limit} decisões (max_decisions em config/autonomy.yml); {REFUSED}");
    }
    append(context, decision, None, &prepared)
}

struct Prepared {
    checks: Vec<String>,
    source: String,
    recorded: bool,
}

fn prepare(context: &Context, decision: &Decision) -> Result<Prepared> {
    let checks = required_checks(context.harness);
    check_known(&checks)?;
    let source = cell(&source_of(context.target));
    let mut recorded = false;
    if RETRIED_GATES.contains(&decision.gate) {
        let path = decisions_path(context.harness, decision.spec)?;
        let content = fs::read_to_string(path).unwrap_or_default();
        recorded = is_recorded(&content, decision, &source, context.since);
    }
    Ok(Prepared {
        checks,
        source,
        recorded,
    })
}

fn append(
    context: &Context,
    decision: &Decision,
    item: Option<&str>,
    prepared: &Prepared,
) -> Result<()> {
    let mut text = cell(&format!("{}: {}", decision.title, decision.ids.join(", ")));
    if let Some(item) = item {
        text = format!("{item}: {text}");
    }
    let (spec, gate) = (decision.spec, decision.gate);
    let checks = prepared.checks.join(",");
    append_row(
        context.harness,
        spec,
        gate,
        &text,
        &checks,
        &prepared.source,
    )
    .map(|_| ())
}

fn source_of(target: &Target) -> String {
    let article = match target {
        Target::Project(_) => "do",
        Target::Spec(_) | Target::Story { .. } | Target::Task { .. } => "da",
    };
    format!("aval {article} {}; {ORIGIN}", target.id())
}

fn check_known(required: &[String]) -> Result<()> {
    let unknown: Vec<&str> = required
        .iter()
        .map(String::as_str)
        .filter(|name| !PROVEN_CHECKS.contains(name))
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    bail!(
        "config/autonomy.yml exige {}, que o {ORIGIN} não sabe comprovar; {REFUSED}",
        unknown.join(", ")
    )
}

/// Há uma decisão da mesma etapa e fonte, posterior ao aval, que cita todas as tarefas (RF-13).
fn is_recorded(content: &str, decision: &Decision, source: &str, since: &str) -> bool {
    markdown_table_rows(content)
        .iter()
        .filter_map(|row| row_parts(row))
        .filter(|row| {
            row.stage == decision.gate && row.source == source && row.date.as_str() >= since
        })
        .any(|row| decision.ids.iter().all(|id| cites(&row.text, id)))
}

fn cites(text: &str, id: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '-')
        .any(|word| word == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINCE: &str = "2026-12-27T10:00:00Z";
    const SOURCE: &str = "aval da SPEC-001; vostok conduct run";

    fn table(date: &str, stage: &str, text: &str, source: &str) -> String {
        format!("# Decisões\n\n| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n| 1 | {date} | {stage} | {text} | C1,C2 | {source} |\n")
    }

    fn recorded(content: &str) -> bool {
        let ids = ["TASK-01".to_string(), "TASK-02".to_string()];
        let decision = Decision {
            spec: "SPEC-001",
            gate: "finish-task",
            title: "Finalização da onda 1".into(),
            ids: &ids,
        };
        is_recorded(content, &decision, SOURCE, SINCE)
    }

    #[test]
    fn unknown_check_is_refused() {
        let mut checks = PROVEN_CHECKS.map(str::to_string).to_vec();
        assert!(check_known(&checks).is_ok());
        checks.push("C7".into());
        let error = check_known(&checks).unwrap_err().to_string();
        assert!(error.contains("exige C7,"), "{error}");
    }

    #[test]
    fn same_decision_after_the_aval_is_reused() {
        let text = "Finalização da onda 1: TASK-01, TASK-02";
        for date in [SINCE, "2026-12-27T10:00:01Z"] {
            assert!(recorded(&table(date, "finish-task", text, SOURCE)));
        }
    }

    #[test]
    fn older_or_partial_decision_is_not_reused() {
        let both = "Finalização da onda 1: TASK-01, TASK-02";
        let other = "aval da SPEC-002; vostok conduct run";
        for (date, stage, text, source) in [
            ("2026-12-27T09:59:59Z", "finish-task", both, SOURCE),
            (SINCE, "finish-task", "Finalização: TASK-01", SOURCE),
            (
                SINCE,
                "finish-task",
                "Finalização: TASK-010, TASK-02",
                SOURCE,
            ),
            (SINCE, "approve-task", both, SOURCE),
            (SINCE, "finish-task", both, other),
        ] {
            assert!(
                !recorded(&table(date, stage, text, source)),
                "{date} {stage} {text} {source}"
            );
        }
    }
}
