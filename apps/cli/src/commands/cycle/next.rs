use crate::cli::Command;
use crate::commands::quick::task_ref::is_quick_id;
use crate::commands::review::ReviewCommand;
use crate::commands::task::{AdjustCommand, ApproveCommand, TaskCommand};

const APPROVED: &str =
    "vostok task wave show {spec} para escolher a onda e ver os comandos de início";
const QUICK_APPROVED: &str =
    "vostok task start {task} --model <MODELO> para iniciar a tarefa avulsa";
pub(super) const STARTED: &str = "executar os passos de vostok task brief {spec} {task} e, ao terminar, vostok task check {spec} {task}";
pub(super) const QUEUED: &str =
    "aguardar a vez da tarefa e iniciá-la com vostok task begin {spec} {task}";
const CHECKED: &str = "vostok task evidence {spec} {task} --antecipada";
const FINISHED: &str = "vostok task status {spec} para a próxima tarefa da onda";
const QUICK_FINISHED: &str = "vostok task commit propose {task} para commitar a tarefa avulsa";
const ADJUSTED: &str = "com a tarefa pending, pedir a aprovação ao usuário (vostok task approve approve {spec} {task}); em execução, seguir os passos mudados";
const REVIEWED: &str = "corrigir os achados bloqueia e rodar vostok review brief {flow} {spec} {task} --persona {persona} --rodada {round}; sem achado bloqueia, seguir a skill";

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}

fn for_task(template: &str, spec: &Option<String>, task: &Option<String>) -> Option<String> {
    let (spec, task) = (filled(spec)?, filled(task)?);
    if is_quick_id(task) {
        return Some(for_quick(template, task));
    }
    Some(template.replace("{spec}", spec).replace("{task}", task))
}

/// Na avulsa, o par de IDs vira só o ID dela.
fn for_quick(template: &str, id: &str) -> String {
    template
        .replace("{spec} {task}", id)
        .replace("{spec}", id)
        .replace("{task}", id)
}

fn approved(id: &str) -> String {
    if is_quick_id(id) {
        for_quick(QUICK_APPROVED, id)
    } else {
        APPROVED.replace("{spec}", id)
    }
}

/// A avulsa concluída não tem onda: o próximo passo é o commit dela.
pub(super) fn finished(task: &str) -> &'static str {
    if is_quick_id(task) {
        QUICK_FINISHED
    } else {
        FINISHED
    }
}

/// O próximo passo depende só dos argumentos: um comando recusado nunca chega a imprimi-lo.
pub fn after(command: &Command) -> Option<String> {
    match command {
        Command::Task(TaskCommand::Approve(ApproveCommand::Approve { spec_id, .. })) => {
            Some(approved(filled(spec_id)?))
        }
        Command::Task(TaskCommand::Start {
            spec_id,
            task_id,
            fila,
            ..
        }) => for_task(if *fila { QUEUED } else { STARTED }, spec_id, task_id),
        Command::Task(TaskCommand::Check { spec_id, task_id }) => {
            for_task(CHECKED, spec_id, task_id)
        }
        Command::Task(TaskCommand::Finish { spec_id, task_id }) => {
            for_task(finished(filled(task_id)?), spec_id, task_id)
        }
        Command::Task(TaskCommand::Adjust(AdjustCommand::Record {
            spec_id, task_id, ..
        })) => for_task(ADJUSTED, spec_id, task_id),
        Command::Review(ReviewCommand::Record {
            flow,
            spec_id,
            task_id: Some(task_id),
            persona: Some(persona),
            rodada,
        }) => Some(
            REVIEWED
                .replace("{flow}", flow)
                .replace("{spec}", spec_id)
                .replace("{task}", task_id)
                .replace("{persona}", persona)
                .replace("{round}", &(rodada.unwrap_or(1) + 1).to_string()),
        ),
        _ => None,
    }
}
