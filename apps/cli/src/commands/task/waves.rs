//! Ondas gravadas nas tarefas, recalculadas quando uma dependência muda.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;

use super::{dependencies_of, status_of, task_entries, task_id_of, TaskDoc, Tasks};
use crate::commands::story::waves::{groups_of, recomputed};

impl Tasks {
    /// Recalcula a onda das tarefas pendentes e aprovadas da spec; só o campo `wave` muda, sem tocar
    /// nos hashes (o front-matter fica fora do hash de conteúdo, e regravá-lo esconderia uma edição
    /// manual sem registro).
    pub(super) fn recompute_waves(&self, spec: &str) -> Result<()> {
        let dir = self.tasks_root.join(spec);
        let prefix = format!("{}-", self.cfg("id.prefix")?);
        let files: Vec<PathBuf> = task_entries(&dir)?
            .into_iter()
            .filter(|file| task_id_of(file).starts_with(&prefix))
            .collect();
        let graph: Vec<(String, Vec<String>)> = files
            .iter()
            .map(|file| (task_id_of(file), dependencies_of(file)))
            .collect();
        let (parked, started): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|file| {
            let status = status_of(file);
            status == self.status.pending || status == self.status.approved
        });
        let started: BTreeMap<String, usize> = started
            .iter()
            .filter_map(|file| {
                let wave = TaskDoc::at(file).get("wave").ok()?;
                Some((task_id_of(file), wave.trim().parse().ok()?))
            })
            .collect();
        let computed = recomputed(&groups_of(&dir)?, &graph, &started);
        for file in &parked {
            let Some(wave) = computed.get(&task_id_of(file)) else {
                continue;
            };
            let wave = wave.to_string();
            if TaskDoc::at(file).get("wave").unwrap_or_default() != wave {
                TaskDoc::at(file).put("wave", &wave)?;
            }
        }
        Ok(())
    }
}
