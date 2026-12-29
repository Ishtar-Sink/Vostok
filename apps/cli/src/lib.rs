//! Biblioteca do binário `vostok`, exposta também para os testes de integração.

pub mod agent_profiles;
pub mod changes;
pub mod cli;
pub mod commands;
pub mod embedded;
pub mod evidence_reuse;
mod frozen_changes;
pub mod harness;
mod head_changes;
pub mod manifest;
pub mod models;
pub mod output_budget;
#[cfg(feature = "painel")]
pub mod painel;
pub mod routing;
pub mod safe_write;
pub mod settings;
pub mod settings_catalog;
pub mod settings_catalog_class;
pub mod settings_catalog_detail;
pub mod settings_catalog_table;
pub mod settings_max_turns;
pub mod support;
