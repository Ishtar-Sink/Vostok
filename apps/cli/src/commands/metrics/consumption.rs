//! Linhas de consumo do bloco de métricas do documento final (SPEC-104 RF-20).

use super::load_config;
use super::report::spec_consumption;
use crate::harness::Harness;

const MILLION: u64 = 1_000_000;
const THOUSAND: u64 = 1_000;
const MILLION_SUFFIX: &str = "mi";
const THOUSAND_SUFFIX: &str = "mil";
const PERCENT: f64 = 100.0;
const DECIMALS: f64 = 100.0;

/// `1 ajuste`, `2 ajustes`.
pub fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Valor em milhões ou milhares com até 2 casas, vírgula decimal e sem zeros à direita.
fn tokens_text(count: u64) -> String {
    let (unit, suffix) = match count {
        c if c >= MILLION => (MILLION, MILLION_SUFFIX),
        c if c >= THOUSAND => (THOUSAND, THOUSAND_SUFFIX),
        _ => return count.to_string(),
    };
    let value = (count as f64 / unit as f64 * DECIMALS).round() / DECIMALS;
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{} {suffix}", text.replace('.', ","))
}

fn percent(share: f64) -> u64 {
    (share * PERCENT).round() as u64
}

/// Vazio sem métricas da spec (FA-06).
pub fn lines(harness: &Harness, spec_id: &str) -> Vec<String> {
    let Some(consumption) = spec_consumption(harness, spec_id) else {
        return Vec::new();
    };
    let baseline = load_config(harness).baseline;
    let (prep, execution, closing) = consumption.stage_shares;
    let calls = |count: u64| plural(count as usize, "chamada", "chamadas");
    vec![
        format!(
            "- Consumo: {} tokens equivalentes (preparo {}%, execução {}%, fechamento {}%), {}",
            tokens_text(consumption.equivalent),
            percent(prep),
            percent(execution),
            percent(closing),
            calls(consumption.calls)
        ),
        format!(
            "- Por tarefa: {} tokens equivalentes e {} (antes: {} e {})",
            tokens_text(consumption.per_task_equivalent),
            calls(consumption.per_task_calls),
            tokens_text(baseline.equivalent_per_task),
            baseline.calls_per_task
        ),
    ]
}
