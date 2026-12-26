//! Tarefa avulsa: o ID QT-NNN fora das specs (SPEC-108).

pub mod aval;
pub mod cancellation;
pub mod commit;
pub mod detailing;
pub mod document;
pub mod new;
pub mod promote;
pub mod task_ref;

/// Status da avulsa que virou spec.
pub(crate) const PROMOTED_STATUS: &str = "promoted";
