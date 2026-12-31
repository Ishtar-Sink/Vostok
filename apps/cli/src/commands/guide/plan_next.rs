//! O que falta e o próximo passo do plano: `vostok plan next` (SPEC-113, RF-02). Só leitura.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::guide::candidates::spec_state;
use crate::commands::guide::report::{Report, Step};
use crate::commands::plan::{plan_tasks, task_path, PlanTask, Workspace};
use crate::commands::review_rounds;
use crate::commands::story::turn::Turn;
use crate::commands::task_detail::{is_to_detail, waiting_detail};
use crate::harness::Harness;
use crate::support::{config_get, template_leftovers};

const LEVEL: &str = "plano";
const REVIEW_FLOW: &str = "plan";
const PLANNED: &str = "planned";
const UNSCORED: [&str; 2] = ["", "-"];

/// A spec `approved` ou `planned` e os caminhos do plano e das tarefas dela.
struct Planning<'a> {
    harness: &'a Harness,
    workspace: Workspace,
    id: &'a str,
    spec: PathBuf,
    plan: PathBuf,
    tasks_dir: PathBuf,
}

/// O plano aberto, com as tarefas que ele descreve.
struct OpenPlan {
    content: String,
    tasks: Vec<PlanTask>,
    extension: bool,
}

pub(crate) fn plan(harness: &Harness, spec_id: &str) -> Result<Report> {
    let state = spec_state(harness, spec_id)?;
    let step = step(harness, spec_id, &state.stage)?;
    Ok(step.into_report(LEVEL, spec_id, &state.status))
}

/// O passo do plano na etapa dada por `spec_state`; o `spec next` o usa em `approved` e `planned`.
pub(crate) fn step(harness: &Harness, spec_id: &str, stage: &str) -> Result<Step> {
    match stage {
        "archived" | "cancelled" => Ok(Step::run("nada a fazer")),
        "approved" => Planning::of(harness, spec_id)?.approved_step(),
        PLANNED => Planning::of(harness, spec_id)?.planned_step(),
        _ => Ok(Step::run(format!("vostok spec next {spec_id}"))),
    }
}

impl<'a> Planning<'a> {
    fn of(harness: &'a Harness, id: &'a str) -> Result<Self> {
        let workspace = Workspace::new(harness.clone());
        Ok(Self {
            spec: workspace.find_spec(id)?,
            plan: workspace.plan_path(id)?,
            tasks_dir: harness.path("tasks")?.join(id),
            harness,
            workspace,
            id,
        })
    }

    fn approved_step(&self) -> Result<Step> {
        let id = self.id;
        if !self.workspace.hash_unchanged(&self.spec)? {
            return Ok(Step::run(format!("vostok spec adjust record-manual {id}")));
        }
        if !self.plan.is_file() {
            return Ok(self.create_step("a spec não tem plano de tarefas", "create"));
        }
        if self.workspace.plan_is_outdated(&self.plan, &self.spec)? {
            return Ok(self.create_step("o plano foi feito para outra versão da spec", "create"));
        }
        self.open_step(&self.open_plan()?)
    }

    fn planned_step(&self) -> Result<Step> {
        let id = self.id;
        let outdated =
            self.plan.is_file() && self.workspace.plan_is_outdated(&self.plan, &self.spec)?;
        let open = if self.plan.is_file() && !outdated {
            Some(self.open_plan()?).filter(|plan| plan.extension)
        } else {
            None
        };
        let existing = self.workspace.existing_tasks(id)?;
        let needed = self.workspace.ids_to_cover(&self.spec, &existing)?;
        if open.is_none() && needed.is_empty() {
            return self.running_step();
        }
        if !self.workspace.hash_unchanged(&self.spec)? {
            return Ok(self.edited_after_planning());
        }
        if let Some(plan) = open {
            return self.open_step(&plan);
        }
        let missing = needed.iter().map(|id| format!("{id} pede tarefa nova"));
        let step = if outdated {
            self.create_step("o plano foi feito para outra versão da spec", "extend")
        } else {
            Step::run(format!("vostok plan extend {id}"))
        };
        Ok(step.missing(missing.collect()))
    }

    /// O plano está todo em tarefas: resta executar ou, com histórias, esperar o aceite do usuário.
    fn running_step(&self) -> Result<Step> {
        let Some(accept) = Turn::load(self.harness, self.id)?.acceptance() else {
            return Ok(Step::run(format!("vostok task wave show {}", self.id)));
        };
        let next = format!(
            "mostrar ao usuário a saída de `{}` e perguntar se ele aceita ou recusa a história",
            accept.next
        );
        Ok(Step::stop(StopKind::User, accept.reason, next))
    }

    fn create_step(&self, reason: &str, action: &str) -> Step {
        Step::stop(
            StopKind::Agent,
            reason,
            format!(
                "criar o plano pela skill plan-tasks, com `vostok plan {action} {}`",
                self.id
            ),
        )
        .skill("plan-tasks")
    }

    fn edited_after_planning(&self) -> Step {
        Step::stop(
            StopKind::Agent,
            "a spec foi editada à mão depois da aprovação",
            format!("registrar a edição pela skill adjust-spec, com `vostok spec adjust record {} \"<resumo>\" --ids <IDs mudados>`", self.id),
        )
        .skill("adjust-spec")
    }

    fn open_plan(&self) -> Result<OpenPlan> {
        let content = fs::read_to_string(&self.plan)
            .with_context(|| format!("não foi possível ler {}", self.plan.display()))?;
        Ok(OpenPlan {
            tasks: plan_tasks(&content, &HashMap::new()),
            extension: self.workspace.extension_of(&content)?.is_some(),
            content,
        })
    }

    fn open_step(&self, plan: &OpenPlan) -> Result<Step> {
        let id = self.id;
        let problems = self.workspace.plan_errors(&plan.content, &self.spec)?;
        if plan.in_creation() {
            return Ok(Step::stop(
                StopKind::Agent,
                "o plano ainda não está completo",
                format!("completar o plano pela skill plan-tasks e rodar `vostok plan score {id}`"),
            )
            .skill("plan-tasks")
            .missing(problems));
        }
        if !self.workspace.hash_unchanged(&self.plan)? {
            return Ok(Step::run(format!("vostok plan adjust record-manual {id}")));
        }
        if !problems.is_empty() {
            return Ok(Step::stop(
                StopKind::Agent,
                "o plano tem problemas",
                "corrigir o que está em `Falta:` pela skill adjust-plan",
            )
            .skill("adjust-plan")
            .missing(problems));
        }
        if self.tasks_created(plan) {
            return self.tasks_step(plan);
        }
        self.approval_step()
    }

    /// A mesma conferência que faz o `create-tasks` recusar uma segunda criação.
    fn tasks_created(&self, plan: &OpenPlan) -> bool {
        if !plan.extension {
            return self.tasks_dir.exists();
        }
        plan.tasks
            .iter()
            .any(|task| task_path(&self.tasks_dir, &task.id).exists())
    }

    fn approval_step(&self) -> Result<Step> {
        let id = self.id;
        if review_rounds::enabled(self.harness, REVIEW_FLOW)?
            && review_rounds::current_round(self.harness, REVIEW_FLOW, id)?.is_none()
        {
            return Ok(Step::stop(
                StopKind::Agent,
                "a versão atual do plano não tem revisão registrada",
                format!("rodar `vostok review brief plan {id}`, passar o roteiro ao revisor e gravar a resposta com `vostok review record plan {id}`"),
            ));
        }
        Ok(Step::stop(
            StopKind::User,
            "o plano espera a aprovação do usuário",
            format!("mostrar ao usuário o plano e a versão de `vostok plan validate {id}`, perguntar se aprova e, com o sim, rodar `vostok plan approve create-tasks {id} --version <versão mostrada ao usuário>`"),
        )
        .skill("approve-plan"))
    }

    fn tasks_step(&self, plan: &OpenPlan) -> Result<Step> {
        let id = self.id;
        let missing = self.task_gaps(plan)?;
        if missing.is_empty() {
            return Ok(Step::run(format!("vostok plan approve mark-planned {id}")));
        }
        Ok(Step::stop(
            StopKind::Agent,
            "há tarefa a detalhar ou com problema",
            format!("detalhar ou corrigir o que está em `Falta:` pela skill approve-plan, a partir de `vostok task detail ready {id}`, e conferir com `vostok plan approve validate {id}`"),
        )
        .skill("approve-plan")
        .missing(missing))
    }

    /// As tarefas à espera de dependências ficam fora, como na aprovação do plano.
    fn task_gaps(&self, plan: &OpenPlan) -> Result<Vec<String>> {
        let pending = config_get(&self.harness.config_file("tasks.yml"), "status.pending")?;
        let waiting = waiting_detail(self.harness, &self.tasks_dir)?;
        let mut errors = self.workspace.tasks_errors(self.id, &plan.content)?;
        let mut gaps = Vec::new();
        for task in plan.tasks.iter().filter(|task| !waiting.contains(&task.id)) {
            let prefix = format!("{}: ", task.id);
            let (own, others): (Vec<String>, Vec<String>) = errors
                .into_iter()
                .partition(|error| error.starts_with(&prefix));
            errors = others;
            if is_to_detail(&task_path(&self.tasks_dir, &task.id), &pending) {
                gaps.push(format!("{prefix}a detalhar"));
                if self.only_to_detail(&task.id, &prefix, &own)? {
                    continue;
                }
            }
            gaps.extend(own);
        }
        gaps.extend(errors);
        Ok(gaps)
    }

    fn only_to_detail(&self, task: &str, prefix: &str, errors: &[String]) -> Result<bool> {
        let texts: Vec<String> = errors
            .iter()
            .map(|error| error.trim_start_matches(prefix).to_string())
            .collect();
        let variables = self.workspace.detailing_variables(self.id, task, &texts)?;
        Ok(variables.is_some())
    }
}

impl OpenPlan {
    /// Com variáveis do template ou sem nenhum perfil calculado, o plano ainda está sendo criado.
    fn in_creation(&self) -> bool {
        let unscored = |task: &PlanTask| UNSCORED.contains(&task.profile.as_str());
        !template_leftovers(&self.content).is_empty()
            || (!self.tasks.is_empty() && self.tasks.iter().all(unscored))
    }
}
