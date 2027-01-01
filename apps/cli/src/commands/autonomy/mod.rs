//! Aval da condução por tarefa, história, spec ou projeto (SPEC-103): registro comum, regra, gravação e níveis.

mod accept_stop;
pub mod conduct;
pub mod context_block;
pub mod gate;
pub mod gate_command;
pub mod grant;
pub mod level;
pub mod level_project;
pub mod level_spec;
pub mod level_story;
pub mod level_task;
pub mod propose;
pub mod record;
pub mod rule;
mod run;
mod run_commit;
mod run_foreign;
mod run_gates;
mod run_lock;
mod run_out;
mod run_record;
mod run_stops;
mod run_tail;
pub mod scope;
pub mod shortcut;
pub mod store;

#[cfg(test)]
mod level_project_tests;
#[cfg(test)]
mod level_spec_tests;
#[cfg(test)]
mod level_task_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod store_tests;
