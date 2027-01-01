//! Status de cada subtarefa, com os nomes da tarefa: o mesmo cálculo para toda saída (SPEC-136,
//! RF-03 e RF-04).

use std::path::Path;

use super::store::{Progress, Status};
use crate::commands::task::{status_of, Tasks};

/// O que o status da tarefa muda nas subtarefas dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskStage {
    Running,
    Blocked,
    Cancelled,
    Other,
}

impl TaskStage {
    pub(crate) fn read(tasks: &Tasks, file: &Path) -> Self {
        let status = status_of(file);
        let known = &tasks.status;
        if status == known.in_progress {
            TaskStage::Running
        } else if status == known.blocked {
            TaskStage::Blocked
        } else if status == known.cancelled {
            TaskStage::Cancelled
        } else {
            TaskStage::Other
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubtaskStatus {
    Pending,
    InProgress,
    Blocked,
    Done,
    Cancelled,
}

impl SubtaskStatus {
    /// Código fixo, que vai no JSON.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SubtaskStatus::Pending => "pending",
            SubtaskStatus::InProgress => "in_progress",
            SubtaskStatus::Blocked => "blocked",
            SubtaskStatus::Done => "done",
            SubtaskStatus::Cancelled => "cancelled",
        }
    }

    /// Nome mostrado no texto, o mesmo da tarefa.
    pub(crate) fn label(self) -> &'static str {
        match self {
            SubtaskStatus::Pending => "pendente",
            SubtaskStatus::InProgress => "em execução",
            SubtaskStatus::Blocked => "bloqueada",
            SubtaskStatus::Done => "concluída",
            SubtaskStatus::Cancelled => "cancelada",
        }
    }
}

/// Status da subtarefa na posição `index` da lista inteira.
pub(crate) fn of(items: &[Progress], index: usize, task: TaskStage) -> SubtaskStatus {
    let done = |item: &Progress| item.record.status == Status::Done;
    if done(&items[index]) {
        return SubtaskStatus::Done;
    }
    if task == TaskStage::Cancelled {
        return SubtaskStatus::Cancelled;
    }
    if !items[..index].iter().all(done) {
        return SubtaskStatus::Pending;
    }
    match task {
        TaskStage::Blocked => SubtaskStatus::Blocked,
        TaskStage::Running => SubtaskStatus::InProgress,
        _ => SubtaskStatus::Pending,
    }
}

/// O que falta na subtarefa da vez: o teste (ou a prova de antes) ou o código.
pub(crate) fn step(items: &[Progress], index: usize, task: TaskStage) -> Option<&'static str> {
    let status = of(items, index, task);
    if !matches!(status, SubtaskStatus::InProgress | SubtaskStatus::Blocked) {
        return None;
    }
    Some(match items[index].record.status {
        Status::Red => "codigo",
        _ => "teste",
    })
}
