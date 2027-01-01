//! Medição de tokens, chamadas e tempo por tarefa e etapa da spec (SPEC-104).

pub mod alarms;
pub mod attribution;
pub mod collect;
pub mod compare;
pub mod consumption;
pub mod counters;
pub mod cursors;
pub mod estimate;
pub mod report;
pub mod store;
mod stories;
pub mod task_prep;
pub mod task_stages;
pub mod transcript;

use anyhow::Result;
use clap::Subcommand;

use crate::harness::Harness;
use crate::support::config_get;
use transcript::Usage;

#[derive(Debug, Subcommand)]
pub enum MetricsCommand {
    /// Coleta da transcrição (hooks Stop e SubagentStop).
    Collect {
        /// --tool codex estima pelos bytes, sem leitor de transcrição.
        #[arg(long, value_enum, default_value_t = Tool::ClaudeCode)]
        tool: Tool,
    },
    /// Relatório por tarefa, spec e projeto.
    Report(report::ReportArgs),
}

/// Ferramenta que chamou a coleta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Tool {
    ClaudeCode,
    Codex,
}

pub fn run(command: MetricsCommand) -> Result<()> {
    match command {
        MetricsCommand::Collect { tool } => collect::run(tool),
        MetricsCommand::Report(args) => report::run(args),
    }
}

/// Pesos dos tokens equivalentes (RN-02).
#[derive(Debug, Clone, PartialEq)]
pub struct Weights {
    pub input: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    pub output: f64,
}

impl Weights {
    pub fn equivalent(&self, usage: &Usage) -> u64 {
        let total = usage.input as f64 * self.input
            + usage.cache_read as f64 * self.cache_read
            + usage.cache_write as f64 * self.cache_write
            + usage.output as f64 * self.output;
        total.round() as u64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alarms {
    pub coordinator_context: u64,
    pub prep_share: f64,
    pub prep_task_factor: f64,
}

/// Números de antes da medição, o "antes" da comparação entre versões (RF-17).
#[derive(Debug, Clone, PartialEq)]
pub struct Baseline {
    pub version: String,
    pub tasks: u64,
    pub equivalent_per_task: u64,
    pub calls_per_task: u64,
    pub median_context: u64,
    pub prep_share: f64,
    pub questions_per_task: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetricsConfig {
    pub enabled: bool,
    pub weights: Weights,
    pub active_gap_seconds: u64,
    pub alarms: Alarms,
    pub baseline: Baseline,
}

const DEFAULT_PREP_TASK_FACTOR: f64 = 1.0;

impl Default for MetricsConfig {
    fn default() -> Self {
        MetricsConfig {
            enabled: true,
            weights: Weights {
                input: 1.0,
                cache_read: 0.1,
                cache_write: 2.0,
                output: 5.0,
            },
            active_gap_seconds: 300,
            alarms: Alarms {
                coordinator_context: 150_000,
                prep_share: 0.5,
                prep_task_factor: DEFAULT_PREP_TASK_FACTOR,
            },
            baseline: Baseline {
                version: "0.15.1".to_string(),
                tasks: 79,
                equivalent_per_task: 1_950_000,
                calls_per_task: 88,
                median_context: 200_000,
                prep_share: 0.54,
                questions_per_task: 2.0,
            },
        }
    }
}

/// Configuração de `config/metrics.yml`; chave ausente ou ilegível fica com o padrão da spec.
pub fn load_config(harness: &Harness) -> MetricsConfig {
    let path = harness.config_file("metrics.yml");
    let text = |key: &str| config_get(&path, key).ok();
    let mut config = MetricsConfig::default();
    set(&mut config.enabled, text("enabled"));
    let weights = &mut config.weights;
    set(&mut weights.input, text("weights.input"));
    set(&mut weights.cache_read, text("weights.cache_read"));
    set(&mut weights.cache_write, text("weights.cache_write"));
    set(&mut weights.output, text("weights.output"));
    set(&mut config.active_gap_seconds, text("active_gap_seconds"));
    set(
        &mut config.alarms.coordinator_context,
        text("alarms.coordinator_context"),
    );
    set(&mut config.alarms.prep_share, text("alarms.prep_share"));
    set(
        &mut config.alarms.prep_task_factor,
        text("alarms.prep_task_factor"),
    );
    if !(config.alarms.prep_task_factor.is_finite() && config.alarms.prep_task_factor > 0.0) {
        config.alarms.prep_task_factor = DEFAULT_PREP_TASK_FACTOR;
    }
    let baseline = &mut config.baseline;
    if let Some(version) = text("baseline.version").filter(|v| !v.is_empty()) {
        baseline.version = version;
    }
    set(&mut baseline.tasks, text("baseline.tasks"));
    set(
        &mut baseline.equivalent_per_task,
        text("baseline.equivalent_per_task"),
    );
    set(
        &mut baseline.calls_per_task,
        text("baseline.calls_per_task"),
    );
    set(
        &mut baseline.median_context,
        text("baseline.median_context"),
    );
    set(&mut baseline.prep_share, text("baseline.prep_share"));
    set(
        &mut baseline.questions_per_task,
        text("baseline.questions_per_task"),
    );
    config
}

fn set<T: std::str::FromStr>(target: &mut T, value: Option<String>) {
    if let Some(parsed) = value.and_then(|value| value.parse().ok()) {
        *target = parsed;
    }
}
