//! Efeito de um ajuste da spec nas tarefas (SPEC-113, RF-06 e RF-07). O cálculo é um só para a
//! consulta, o registro do ajuste e a reaprovação, e só lê.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::commands::guide::report::Report;
use crate::commands::spec::{id_list_field, spec_item_ids, Specs};
use crate::commands::spec_manual::find_adjustable_with;
use crate::commands::task::{inline_list, status_of, task_entries, task_id_of, TaskDoc, Tasks};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Treatment {
    Redo,
    Adjust,
    Done,
}

/// Quando o impacto é mostrado: antes da reaprovação ou depois de ela mudar as tarefas.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Moment {
    Forecast,
    Applied,
}

#[derive(Debug)]
pub(crate) struct AffectedTask {
    pub(crate) id: String,
    pub(crate) file: PathBuf,
    pub(crate) covered: Vec<String>,
    pub(crate) treatment: Treatment,
}

#[derive(Debug)]
pub(crate) struct Impact {
    pub(crate) spec_id: String,
    pub(crate) ids: Vec<String>,
    pub(crate) tasks: Vec<AffectedTask>,
    pub(crate) done_only: Vec<String>,
    pub(crate) uncovered: Vec<String>,
    pub(crate) has_tasks: bool,
    pub(crate) plan_outdated: bool,
    pub(crate) reopens_tasks: bool,
}

pub(crate) fn run(harness: &Harness, spec_id: &str, ids: Option<&str>) -> Result<Report> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let given = ids.map(parse_ids).transpose()?;
    let refined = find_adjustable_with(&specs, spec_id, true)?;
    let (impact, next) = match given {
        Some(given) => (
            cited(&specs, &refined, spec_id, &given)?,
            format!(
                "registrar o ajuste com: vostok spec adjust record {spec_id} \"<resumo>\" --ids {}",
                given.join(",")
            ),
        ),
        None => {
            let changed = id_list_field(&refined, "changed_ids");
            if changed.is_empty() {
                bail!("a spec {spec_id} não tem IDs mudados à espera da reaprovação; informe-os em --ids");
            }
            (
                of(&specs, &refined, spec_id, &changed)?,
                "pedir a reaprovação (skill approve-spec)".to_string(),
            )
        }
    };
    let report = Report::new(next)
        .field("ids", impact.ids.clone())
        .field("refazer", impact.treated(Treatment::Redo))
        .field("ajustar", impact.treated(Treatment::Adjust))
        .field("concluidas", impact.treated(Treatment::Done))
        .field("sem_tarefa", impact.needing_task())
        .field("plano_desatualizado", impact.plan_outdated);
    let text = impact.text(Moment::Forecast);
    Ok(text.lines().fold(report, |report, line| report.line(line)))
}

pub(crate) fn parse_ids(value: &str) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for id in value.split(',').map(str::trim).filter(|id| !id.is_empty()) {
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    if ids.is_empty() {
        bail!("informe ao menos um ID em --ids");
    }
    Ok(ids)
}

/// Impacto dos IDs citados junto com os que já esperam a reaprovação. Recusa ID fora da spec.
pub(crate) fn cited(
    specs: &Specs,
    refined: &Path,
    spec_id: &str,
    ids: &[String],
) -> Result<Impact> {
    let known = spec_item_ids(&fs::read_to_string(refined)?);
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| !known.contains(*id))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        bail!(
            "IDs inexistentes na spec {spec_id}: {}; nenhum ajuste registrado",
            unknown.join(", ")
        );
    }
    let mut changed = id_list_field(refined, "changed_ids");
    for id in ids {
        if !changed.contains(id) {
            changed.push(id.clone());
        }
    }
    of(specs, refined, spec_id, &changed)
}

pub(crate) fn of(specs: &Specs, refined: &Path, spec_id: &str, ids: &[String]) -> Result<Impact> {
    let harness = &specs.harness;
    // Tasks::new carrega o layout das tarefas, que TaskDoc usa para ler cada uma.
    let tasks = Tasks::new(harness.clone())?;
    let files = task_files(&tasks, spec_id)?;
    let planned =
        frontmatter_get(refined, "status").unwrap_or_default() == specs.status("planned")?;
    let mut impact = Impact {
        spec_id: spec_id.to_string(),
        ids: ids.to_vec(),
        tasks: Vec::new(),
        done_only: Vec::new(),
        uncovered: Vec::new(),
        has_tasks: !files.is_empty(),
        plan_outdated: harness
            .path("plans")?
            .join(format!("{spec_id}.md"))
            .is_file(),
        reopens_tasks: planned || !id_list_field(refined, "changed_ids").is_empty(),
    };
    if impact.reopens_tasks {
        impact.classify(&tasks, files);
    }
    Ok(impact)
}

fn task_files(tasks: &Tasks, spec_id: &str) -> Result<Vec<PathBuf>> {
    let dir = tasks.tasks_root.join(spec_id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let config = tasks.harness.config_file("tasks.yml");
    let prefix = format!("{}-", config_get(&config, "id.prefix")?);
    let mut files = task_entries(&dir)?;
    files.retain(|file| task_id_of(file).starts_with(&prefix));
    Ok(files)
}

impl Impact {
    /// Tarefa cancelada conta o ID como coberto, mas não recebe tratamento.
    fn classify(&mut self, tasks: &Tasks, files: Vec<PathBuf>) {
        let mut in_done: Vec<String> = Vec::new();
        let mut in_other: Vec<String> = Vec::new();
        for file in files {
            let mut covered = inline_list(&TaskDoc::at(&file).get("covers").unwrap_or_default());
            covered.retain(|id| self.ids.contains(id));
            if covered.is_empty() {
                continue;
            }
            let treatment = treatment_of(tasks, &status_of(&file));
            let bucket = if treatment == Some(Treatment::Done) {
                &mut in_done
            } else {
                &mut in_other
            };
            bucket.extend(covered.iter().cloned());
            if let Some(treatment) = treatment {
                self.tasks.push(AffectedTask {
                    id: task_id_of(&file),
                    file,
                    covered,
                    treatment,
                });
            }
        }
        for id in self.ids.iter().filter(|id| !in_other.contains(id)) {
            if in_done.contains(id) {
                self.done_only.push(id.clone());
            } else {
                self.uncovered.push(id.clone());
            }
        }
    }

    fn treated(&self, treatment: Treatment) -> Vec<String> {
        self.tasks
            .iter()
            .filter(|task| task.treatment == treatment)
            .map(|task| task.id.clone())
            .collect()
    }

    fn needing_task(&self) -> Vec<String> {
        [self.uncovered.as_slice(), self.done_only.as_slice()].concat()
    }

    pub(crate) fn text(&self, moment: Moment) -> String {
        let mut lines = if self.reopens_tasks {
            self.task_lines(moment)
        } else if self.has_tasks {
            vec![
                "A reaprovação não muda as tarefas já criadas: só uma spec planned as reabre."
                    .into(),
            ]
        } else {
            vec!["Nenhuma tarefa existe.".into()]
        };
        if self.plan_outdated && matches!(moment, Moment::Forecast) {
            lines.push("O plano fica desatualizado; refaça-o depois da reaprovação.".into());
        }
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    fn task_lines(&self, moment: Moment) -> Vec<String> {
        let (redo, adjust) = match moment {
            Moment::Forecast => (
                "A detalhar de novo (voltam a 'pending'; skill adjust-task)",
                "Tarefas em execução que recebem o ajuste",
            ),
            Moment::Applied => (
                "A detalhar de novo (voltaram a 'pending'; skill adjust-task)",
                "Ajuste registrado nas tarefas em execução",
            ),
        };
        let done = "Concluídas que cobrem os IDs, sem mudança";
        let mut lines: Vec<String> = [
            (redo, Treatment::Redo),
            (adjust, Treatment::Adjust),
            (done, Treatment::Done),
        ]
        .into_iter()
        .map(|(label, treatment)| (label, self.treated(treatment)))
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(label, ids)| format!("{label}: {}", ids.join(", ")))
        .collect();
        if self.tasks.is_empty() {
            lines.push(format!(
                "Nenhuma tarefa cobre os IDs mudados ({}); nenhuma é refeita.",
                self.ids.join(", ")
            ));
        }
        let needing = self.needing_task();
        if !needing.is_empty() {
            let extend = match moment {
                Moment::Forecast => {
                    format!(
                        "; depois da reaprovação: vostok plan extend {}",
                        self.spec_id
                    )
                }
                Moment::Applied => String::new(),
            };
            lines.push(format!(
                "IDs que pedem tarefa nova: {}{extend}",
                needing.join(", ")
            ));
        }
        lines
    }
}

fn treatment_of(tasks: &Tasks, status: &str) -> Option<Treatment> {
    if status == tasks.status.done {
        Some(Treatment::Done)
    } else if status == tasks.status.pending || status == tasks.status.approved {
        Some(Treatment::Redo)
    } else if tasks.is_running(status) {
        Some(Treatment::Adjust)
    } else {
        None
    }
}
