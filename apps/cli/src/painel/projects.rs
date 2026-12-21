//! Leitura dos projetos para o painel: o resumo da lista e o detalhe de um projeto, com a pausa (SPEC-127).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::read::{
    by_status_json, estado_pairs, loops_value, pair_value, project_autonomy_json,
    strip_frontmatter, Layout,
};
use super::{json, not_found, safe_segment, Reply};
use crate::commands::loops;
use crate::commands::project;

impl Layout<'_> {
    pub(super) fn project_summary(&self, dir: &Path, archived: bool) -> serde_json::Value {
        let state = estado_pairs(&dir.join(project::STATE_FILE));
        let id = pair_value(&state, "id");
        let (children, by_status, tasks_done, tasks_total) = self.children_progress(&id);
        serde_json::json!({
            "id": id,
            "title": pair_value(&state, "title"),
            "status": pair_value(&state, "status"),
            "created_at": pair_value(&state, "created_at"),
            "archived": archived,
            "specs_total": children.len(),
            "by_status": by_status,
            "tasks_done": tasks_done,
            "tasks_total": tasks_total,
            "paused_at": pair_value(&state, "paused_at"),
            "paused_reason": pair_value(&state, "paused_reason"),
        })
    }

    /// Filhas do projeto com as tarefas de cada uma, a contagem por status e os totais de tarefas.
    fn children_progress(
        &self,
        id: &str,
    ) -> (Vec<serde_json::Value>, serde_json::Value, usize, usize) {
        let harness = self.harness();
        let children = project::children(&harness, id).unwrap_or_default();
        let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut tasks_done, mut tasks_total) = (0, 0);
        let items = children
            .iter()
            .filter(|child| !child.is_cancelled())
            .map(|child| {
                let (done, total) = project::task_progress(&harness, &child.id);
                tasks_done += done;
                tasks_total += total;
                *by_status.entry(child.status.as_str()).or_default() += 1;
                serde_json::json!({
                    "id": child.id,
                    "title": child.title,
                    "status": child.status,
                    "tasks_done": done,
                    "tasks_total": total,
                })
            })
            .collect();
        (items, by_status_json(&by_status), tasks_done, tasks_total)
    }

    pub(super) fn project(&self, id: &str) -> Result<Reply, Reply> {
        let safe_id = safe_segment(id)?;
        if !project::is_project_id(safe_id) {
            return Err(not_found());
        }
        let harness = self.harness();
        let open = project::project_dir(&harness, safe_id);
        let archived = !open.join(project::STATE_FILE).is_file();
        let dir = if archived {
            self.archive.join(safe_id)
        } else {
            open
        };
        let state_file = dir.join(project::STATE_FILE);
        let state_text = fs::read_to_string(&state_file).map_err(|_| not_found())?;
        let state = estado_pairs(&state_file);
        let brief = fs::read_to_string(dir.join(project::BRIEF_FILE)).unwrap_or_default();
        let (children, by_status, tasks_done, tasks_total) = self.children_progress(safe_id);
        let all_children = project::children(&harness, safe_id).unwrap_or_default();
        let meta: serde_json::Map<String, serde_json::Value> = [
            "id",
            "title",
            "status",
            "created_at",
            "research",
            "research_reason",
            "paused_at",
            "paused_reason",
        ]
        .iter()
        .map(|key| (key.to_string(), pair_value(&state, key).into()))
        .collect();
        Ok(json(
            serde_json::json!({
                "meta": meta,
                "path": self.relative(&dir),
                "archived": archived,
                "brief": strip_frontmatter(&brief),
                "waves": self.project_waves(&dir, &all_children),
                "pendencies": self.project_pendencies(safe_id, &brief),
                "loops": loops_value(&loops::list(&harness, &loops::Scope::Project(safe_id.to_string()))),
                "autonomy": project_autonomy_json(&state_text),
                "children": children,
                "cancelled": self.cancelled_json(safe_id),
                "by_status": by_status,
                "tasks_done": tasks_done,
                "tasks_total": tasks_total,
            })
            .to_string(),
        ))
    }
}
