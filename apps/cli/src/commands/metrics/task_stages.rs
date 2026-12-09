//! Preparo e execução de cada tarefa no relatório (SPEC-123, RF-22).

use super::report::PREP;
use super::store::MetricsFile;

pub(crate) fn prep_of(file: &MetricsFile) -> u64 {
    file.stages.get(PREP).map_or(0, |stage| stage.equivalent)
}

pub(crate) fn execution_of(file: &MetricsFile) -> u64 {
    file.equivalent.saturating_sub(prep_of(file))
}

pub(crate) fn summary(file: &MetricsFile) -> String {
    format!(
        "preparo {} · execução {}",
        prep_of(file),
        execution_of(file)
    )
}
