//! A linha `Próximo:` dos comandos que mudam o estado, calculada pelo `next` do nível (SPEC-113,
//! RF-22).

use crate::cli::Command;
use crate::commands::cycle::outcome::Outcome;
use crate::commands::finalize::FinalizeCommand;
use crate::commands::guide::{plan_next, project_next, spec_next};
use crate::commands::plan::PlanCommand;
use crate::commands::plan_shown::ApproveCommand as PlanApprove;
use crate::commands::project::ProjectCommand;
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::review::ReviewCommand;
use crate::commands::spec::{ApproveCommand as SpecApprove, SpecCommand};
use crate::harness::Harness;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Level {
    Spec,
    Plan,
    Project,
}

impl Level {
    fn command(self) -> &'static str {
        match self {
            Level::Spec => "spec",
            Level::Plan => "plan",
            Level::Project => "project",
        }
    }
}

/// O item de um comando que já traz o ID nos argumentos. `spec new` e `project new` ficam fora:
/// o ID só existe depois de gravar, e eles chamam `announce` sozinhos.
pub(crate) fn target(command: &Command) -> Option<(Level, String)> {
    let (level, id) = match command {
        Command::Spec(command) => (Level::Spec, spec_target(command)?),
        Command::Plan(command) => (Level::Plan, plan_target(command)?),
        Command::Project(command) => (Level::Project, project_target(command)?),
        // A tarefa avulsa não é spec: não há `next` de nível para ela.
        Command::Finalize(command) => (
            Level::Spec,
            finalize_target(command).filter(|id| !is_quick_id(id))?,
        ),
        Command::Review(command) => return review_target(command),
        _ => return None,
    };
    Some((level, id.to_string()))
}

fn spec_target(command: &SpecCommand) -> Option<&str> {
    match command {
        SpecCommand::Refine { spec_id, .. } => spec_id.as_deref(),
        SpecCommand::Approve(SpecApprove::Approve { spec_id, .. }) => Some(spec_id),
        _ => None,
    }
}

fn plan_target(command: &PlanCommand) -> Option<&str> {
    match command {
        PlanCommand::Create { spec_id } | PlanCommand::Extend { spec_id, .. } => Some(spec_id),
        PlanCommand::Approve(
            PlanApprove::CreateTasks { spec_id, .. } | PlanApprove::MarkPlanned { spec_id },
        ) => Some(spec_id),
        _ => None,
    }
}

fn project_target(command: &ProjectCommand) -> Option<&str> {
    match command {
        ProjectCommand::Approve { project_id, .. }
        | ProjectCommand::MarkClear { project_id }
        | ProjectCommand::Attach { project_id, .. }
        | ProjectCommand::Detach { project_id, .. } => Some(project_id),
        _ => None,
    }
}

fn finalize_target(command: &FinalizeCommand) -> Option<&str> {
    match command {
        FinalizeCommand::Create { spec_id }
        | FinalizeCommand::Build { spec_id }
        | FinalizeCommand::Archive { spec_id } => Some(spec_id),
        _ => None,
    }
}

/// Só o registro de spec e de plano: o da diff leva a tarefa e já tem o próximo passo do ciclo.
fn review_target(command: &ReviewCommand) -> Option<(Level, String)> {
    let ReviewCommand::Record {
        flow,
        spec_id,
        task_id: None,
        persona: None,
        ..
    } = command
    else {
        return None;
    };
    let level = match flow.as_str() {
        "spec" => Level::Spec,
        "plan" => Level::Plan,
        _ => return None,
    };
    Some((level, spec_id.clone()))
}

/// Imprime a linha do nível. A ação já foi gravada: a falha do cálculo vira aviso, sem mudar o
/// código de saída.
pub(crate) fn announce(harness: &Harness, level: Level, id: &str) {
    let report = match level {
        Level::Spec => spec_next::spec(harness, id),
        Level::Plan => plan_next::plan(harness, id),
        Level::Project => project_next::project(harness, id),
    };
    let next = match report {
        Ok(report) => report.next_step().to_string(),
        Err(error) => {
            eprintln!(
                "Aviso: a ação foi concluída, mas o próximo passo não pôde ser calculado: {error:#}"
            );
            format!(
                "resolver o que o aviso diz e rodar `vostok {} next {id}`",
                level.command()
            )
        }
    };
    print!("{}", Outcome::new(next).text());
}
