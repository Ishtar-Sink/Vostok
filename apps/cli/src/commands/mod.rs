//! Um módulo por grupo de comandos.

pub mod autonomy;
pub mod bug;
pub mod build;
pub mod child_autonomy;
pub mod commit;
pub mod context;
pub mod cycle;
pub mod decision;
pub(crate) mod decision_answer;
mod decision_config;
mod decision_report;
pub mod documents;
pub(crate) mod documents_shown;
pub mod evidence_fields;
pub mod evidence_marks;
pub mod finalize;
pub mod finalize_cancelled;
mod finalize_checks;
pub mod finalize_files;
mod finalize_inline;
pub mod finalize_light;
pub mod finalize_light_content;
pub mod guide;
pub mod hook;
pub mod hook_commit;
pub mod hook_refusals;
pub mod hook_stop;
pub mod init;
pub mod issue;
pub mod loops;
pub mod memory;
pub mod metrics;
pub mod painel;
pub mod persona;
pub mod personal_data;
pub mod plan;
pub mod plan_shown;
pub mod project;
pub mod project_pause;
pub mod project_questions;
pub mod project_shown;
pub mod project_state;
pub mod project_wave;
pub mod question;
pub mod quick;
pub mod record_time;
pub mod rehearsal;
pub mod report_new;
pub mod report_publish;
pub mod review;
pub mod review_file;
pub mod review_rounds;
pub mod rules;
pub mod rules_budget;
pub mod rules_edit;
pub mod rules_shown;
pub mod short_output;
pub mod shown_version;
pub mod skill;
pub mod spec;
pub mod spec_issue;
pub(crate) mod spec_manual;
pub(crate) mod spec_shown;
pub mod suggest;
pub mod task;
pub mod task_cancel;
pub mod task_cancel_rollback;
pub mod task_detail;
pub mod task_flow;
pub mod task_later;
pub mod tool_hooks;
pub mod update;
pub mod update_defaults;
pub mod update_maps;
pub mod update_required;

use anyhow::{bail, Result};

/// Resposta dos subcomandos que ainda não foram reescritos.
pub fn not_implemented(name: &str) -> Result<()> {
    bail!("'vostok {name}' ainda não foi implementado")
}
