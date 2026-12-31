//! Criação das tarefas de um plano aprovado, com as histórias do mapa ou sem elas (SPEC-115, RF-09 e
//! RF-10).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::{as_list, plan_tasks, plan_waves, problems_message, read, render_lines, write};
use super::{PlanTask, Workspace};
use crate::commands::plan_shown::require_plan_version;
use crate::commands::story::plan_map;
use crate::commands::story::store::{self, Planned};
use crate::commands::task::layout;
use crate::commands::task_flow;
use crate::support::yaml_escape;

/// O que vale para todas as tarefas de uma aprovação.
struct Batch<'a> {
    spec_id: &'a str,
    plan: &'a str,
    waves: BTreeMap<String, usize>,
    pending: String,
    stories: Planned,
}

impl Workspace {
    pub(super) fn create_tasks(
        &self,
        spec_id: &str,
        version: Option<&str>,
        no_stories: bool,
    ) -> Result<()> {
        let plan = self.plan_to_approve(spec_id)?;
        let spec = self.find_spec(spec_id)?;
        let blockers = self.plan_blockers(spec_id, &plan, &spec)?;
        if !blockers.is_empty() {
            return Err(problems_message(
                format!("o plano de {spec_id} não pode ser aprovado; nada foi alterado:"),
                &blockers,
            ));
        }
        let target = self.tasks_dir(spec_id)?;
        let plan = read(&plan)?;
        self.require_free_slots(spec_id, &plan, &target)?;
        if no_stories && !store::load(&target)?.is_empty() {
            bail!("o plano estende uma spec com histórias; aprove-o sem --no-stories");
        }
        require_plan_version(spec_id, &plan, version)?;
        let batch = self.batch(spec_id, &plan, &target, no_stories)?;
        let tasks = plan_tasks(&plan, &self.profile_legacy());
        self.write_batch(&batch, &tasks, &target)?;
        self.report_created(&batch, &tasks, &target);
        if no_stories && plan_map::rows(&plan).is_some() {
            println!("{}", waves_line(&batch.waves));
        }
        print!("{}", self.count_create_tasks(spec_id));
        Ok(())
    }

    fn require_free_slots(&self, spec_id: &str, plan: &str, target: &Path) -> Result<()> {
        if self.extension_of(plan)?.is_none() {
            if target.exists() {
                bail!(
                    "a pasta de tarefas de {spec_id} já existe: {}",
                    target.display()
                );
            }
            return Ok(());
        }
        for task in plan_tasks(plan, &self.profile_legacy()) {
            let folder = target.join(&task.id);
            let single = target.join(format!("{}.md", task.id));
            if let Some(found) = [folder, single].into_iter().find(|path| path.exists()) {
                bail!(
                    "a pasta da tarefa {} já existe: {}",
                    task.id,
                    found.display()
                );
            }
        }
        Ok(())
    }

    fn batch<'a>(
        &self,
        spec_id: &'a str,
        plan: &'a str,
        target: &Path,
        no_stories: bool,
    ) -> Result<Batch<'a>> {
        let (waves, stories) = if no_stories {
            let plan = plan_map::without_section(plan);
            (plan_waves(&plan), Planned::default())
        } else {
            (plan_waves(plan), store::planned(plan, target)?)
        };
        Ok(Batch {
            spec_id,
            plan,
            waves,
            pending: self.task_setting("status.pending")?,
            stories,
        })
    }

    /// Tudo é montado em memória e gravado junto: ou todas as tarefas existem, ou nenhuma.
    fn write_batch(&self, batch: &Batch, tasks: &[PlanTask], target: &Path) -> Result<()> {
        let templates = self.folder_templates()?;
        let mut files: Vec<(PathBuf, String)> = batch.stories.files.clone();
        for task in tasks {
            let values = task_values(batch, task);
            for (name, template) in &templates {
                let mut content = render_lines(template, &values);
                if let Some(story) = batch.stories.of_task.get(&task.id) {
                    if *name == layout().state {
                        content.push_str(&format!("story: {story}\n"));
                    }
                }
                files.push((target.join(&task.id).join(name), content));
            }
        }
        for (path, content) in &files {
            fs::create_dir_all(path.parent().unwrap_or(target))
                .with_context(|| format!("não foi possível criar {}", target.display()))?;
            write(path, content)?;
        }
        let field = self.spec_setting("content_hash_field")?;
        for task in tasks {
            crate::commands::oracle::store_new_task(&target.join(&task.id), &field)?;
        }
        Ok(())
    }

    fn report_created(&self, batch: &Batch, tasks: &[PlanTask], target: &Path) {
        println!(
            "Tarefas de {} criadas em {}:",
            batch.spec_id,
            target.display()
        );
        let mut ids: Vec<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
        ids.sort_unstable();
        for id in ids {
            println!("- {id}/");
        }
        let Planned {
            created, updated, ..
        } = &batch.stories;
        for (label, ids) in [("criadas", created), ("atualizadas", updated)] {
            if !ids.is_empty() {
                println!("Histórias {label}: {}", ids.join(", "));
            }
        }
    }
}

fn waves_line(waves: &BTreeMap<String, usize>) -> String {
    let waves: Vec<String> = waves
        .iter()
        .map(|(id, wave)| format!("{id} {wave}"))
        .collect();
    format!("Criadas sem histórias; ondas: {}", waves.join(", "))
}

fn task_values(batch: &Batch, task: &PlanTask) -> HashMap<&'static str, String> {
    let depends = as_list(&task.depends);
    let blocked_by = if depends.is_empty() {
        "-".to_string()
    } else {
        depends.clone()
    };
    let wave = batch.waves.get(&task.id).copied().unwrap_or(1);
    HashMap::from([
        ("TASK_ID", task.id.clone()),
        ("SPEC_ID", batch.spec_id.to_string()),
        ("TASK_TITLE", task.title.clone()),
        ("TASK_TITLE_YAML", yaml_escape(&task.title)),
        ("TASK_DESCRIPTION_YAML", yaml_escape(&task.description)),
        ("TASK_EFFORT", task.effort.clone()),
        ("TASK_PROFILE", task.profile.clone()),
        (
            "TASK_HIGH_RISK",
            task_flow::risk_value(batch.plan, &task.id),
        ),
        ("TASK_PERSONA", task.persona.clone()),
        ("TASK_WAVE", wave.to_string()),
        ("TASK_DEPENDS", depends),
        ("TASK_CLOSES_AFTER", as_list(&task.closes)),
        ("TASK_COVERS", as_list(&task.covers)),
        ("TASK_TYPE", task.kind.clone()),
        ("TASK_STATUS", batch.pending.clone()),
        ("TASK_BLOCKED_BY", blocked_by),
    ])
}
