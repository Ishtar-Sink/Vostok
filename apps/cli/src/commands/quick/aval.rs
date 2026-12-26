//! Aval da tarefa avulsa no `decision log`, no relatório e na conferência autônoma (SPEC-108, RF-08).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::autonomy::level::{self, Standing};
use crate::commands::autonomy::record::Target;
use crate::commands::autonomy::store;
use crate::commands::quick::task_ref;
use crate::commands::{decision, spec, task};
use crate::harness::Harness;

fn target_of(id: &str) -> Target {
    Target::Task {
        spec: id.to_string(),
        task: id.to_string(),
    }
}

/// Tarefas de uma pasta de `work/tasks`; a da avulsa é a própria tarefa.
pub(crate) fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    if task_ref::is_quick_folder(dir) {
        return Ok(vec![dir.to_path_buf()]);
    }
    task::task_entries(dir)
}

/// Recusa fora do aval ativo da spec ou da avulsa; `refused` fecha a frase.
pub(crate) fn require_autonomy(harness: &Harness, spec_id: &str, refused: &str) -> Result<()> {
    if !task_ref::is_quick_id(spec_id) {
        return decision::require_autonomy(harness, spec_id, refused);
    }
    let standing = level::standing(harness, &target_of(spec_id))?;
    if standing != Standing::Active {
        bail!("{}; {refused}.", standing.reason(spec_id));
    }
    Ok(())
}

/// Aval gravado na spec ou na avulsa, ativo ou não.
pub(crate) fn autonomy_of(harness: &Harness, spec_id: &str) -> Result<Option<spec::Autonomy>> {
    if !task_ref::is_quick_id(spec_id) {
        let (_, autonomy, _) = spec::autonomy_state(harness, spec_id)?;
        return Ok(autonomy);
    }
    let record = store::load(harness, &target_of(spec_id))?;
    Ok(record.map(|record| spec::Autonomy {
        desde: record.desde,
        ate: record.ate,
        motivo: record.motivo,
        data: record.data,
        regra: record.regra,
        projeto: None,
        revogado: record.revogado,
        revogado_motivo: record.revogado_motivo,
    }))
}
