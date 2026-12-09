//! Os três alertas do relatório: contexto acima do teto, preparo acima do teto e saída truncada (SPEC-104 RF-18).

use anyhow::Result;
use serde_json::{json, Value};

use super::report::stages_of;
use super::store::{self, MetricsFile};
use super::task_stages::{execution_of, prep_of};
use super::{load_config, MetricsConfig};
use crate::harness::Harness;

pub const CONTEXT_KIND: &str = "coordinator_context";
pub const PREP_KIND: &str = "prep_share";
pub const PREP_TASK_KIND: &str = "prep_task";
pub const TRUNCATED_KIND: &str = "truncated_output";
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub kind: &'static str,
    pub scope: String,
    pub value: f64,
    pub limit: f64,
}

fn scope_of(file: &MetricsFile) -> String {
    match &file.task {
        Some(task) => format!("{}/{task}", file.spec),
        None => file.spec.clone(),
    }
}

/// Alertas das specs do relatório, com a configuração lida uma vez.
pub fn report_alerts(harness: &Harness, spec_ids: &[String]) -> Result<Vec<Alert>> {
    let config = load_config(harness);
    let dir = store::metrics_dir(harness);
    let mut alerts = Vec::new();
    for spec_id in spec_ids {
        let files = store::load_spec_metrics(&dir, spec_id)?;
        alerts.extend(spec_alerts(spec_id, &files, &config));
    }
    Ok(alerts)
}

pub fn spec_alerts(spec_id: &str, files: &[MetricsFile], config: &MetricsConfig) -> Vec<Alert> {
    let mut alerts = Vec::new();
    let limit = config.alarms.coordinator_context;
    let largest = files.iter().max_by_key(|file| file.main_max_context);
    if let Some(file) = largest.filter(|file| file.main_max_context > limit) {
        alerts.push(Alert {
            kind: CONTEXT_KIND,
            scope: scope_of(file),
            value: file.main_max_context as f64,
            limit: limit as f64,
        });
    }
    let limit = config.alarms.prep_share;
    if let Some(share) = prep_share(files).filter(|share| *share > limit) {
        alerts.push(Alert {
            kind: PREP_KIND,
            scope: spec_id.to_string(),
            value: (share * PERCENT).round() / PERCENT,
            limit,
        });
    }
    alerts.extend(task_prep_alerts(files, config.alarms.prep_task_factor));
    let mut truncated: Vec<Alert> = files
        .iter()
        .filter(|file| file.truncated_outputs > 0)
        .map(|file| Alert {
            kind: TRUNCATED_KIND,
            scope: scope_of(file),
            value: file.truncated_outputs as f64,
            limit: 0.0,
        })
        .collect();
    truncated.sort_by(|a, b| a.scope.cmp(&b.scope));
    alerts.extend(truncated);
    alerts
}

/// Tarefa sem execução medida não alerta: não há o que comparar (CB-05).
fn task_prep_alerts(files: &[MetricsFile], factor: f64) -> Vec<Alert> {
    let mut alerts: Vec<Alert> = files
        .iter()
        .filter(|file| file.task.is_some())
        .filter_map(|file| {
            let (prep, execution) = (prep_of(file), execution_of(file));
            let limit = execution as f64 * factor;
            (execution > 0 && prep as f64 > limit).then(|| Alert {
                kind: PREP_TASK_KIND,
                scope: scope_of(file),
                value: prep as f64,
                limit,
            })
        })
        .collect();
    alerts.sort_by(|a, b| a.scope.cmp(&b.scope));
    alerts
}

/// Preparo sobre a soma das três etapas, com a execução somando as tarefas.
fn prep_share(files: &[MetricsFile]) -> Option<f64> {
    let (prep, execution, closing) = stages_of(files);
    let sum = prep + execution + closing;
    (sum > 0).then(|| prep as f64 / sum as f64)
}

pub fn lines(alerts: &[Alert]) -> Vec<String> {
    if alerts.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["Alertas".to_string()];
    for alert in alerts {
        let scope = &alert.scope;
        lines.push(match alert.kind {
            CONTEXT_KIND => format!(
                "  - contexto acima do teto em {scope}: {} de {}",
                alert.value.round(),
                alert.limit.round()
            ),
            PREP_KIND => format!(
                "  - preparo acima do teto em {scope}: {}% de {}%",
                (alert.value * PERCENT).round(),
                (alert.limit * PERCENT).round()
            ),
            PREP_TASK_KIND => format!(
                "  - preparo acima da execução em {scope}: {} de {}",
                alert.value.round(),
                alert.limit.round()
            ),
            _ => format!("  - saída truncada em {scope}: {}", alert.value.round()),
        });
    }
    lines
}

/// Seção do texto: uma linha em branco antes dos alertas, nada sem alertas.
pub fn section(alerts: &[Alert]) -> Vec<String> {
    let lines = lines(alerts);
    if lines.is_empty() {
        return lines;
    }
    std::iter::once(String::new()).chain(lines).collect()
}

pub fn to_json(alerts: &[Alert]) -> Value {
    let items: Vec<Value> = alerts
        .iter()
        .map(|alert| {
            let (value, limit) = if alert.kind == PREP_KIND {
                (json!(alert.value), json!(alert.limit))
            } else {
                (json!(alert.value as u64), json!(alert.limit as u64))
            };
            json!({ "kind": alert.kind, "scope": alert.scope, "value": value, "limit": limit })
        })
        .collect();
    Value::Array(items)
}
