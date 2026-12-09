//! Tarefa cancelada (SPEC-119): a regra única de tarefa fechada, `done` ou `cancelled`, usada pela onda, pelas dependências, pela spec `implemented` e pela condução.

use crate::commands::task::Statuses;
use crate::harness::Harness;
use crate::support::config_get;

/// Status de cancelada do harness instalado antes da chave `status.cancelled` (SPEC-119).
const CANCELLED_DEFAULT: &str = "cancelled";

/// Status de cancelada de `config/tasks.yml`, ou o padrão quando a chave não existe.
pub(crate) fn cancelled_status(harness: &Harness) -> String {
    config_get(&harness.config_file("tasks.yml"), "status.cancelled")
        .unwrap_or_else(|_| CANCELLED_DEFAULT.to_string())
}

/// Tarefa fechada: concluída ou cancelada.
pub(crate) fn is_closed(status: &str, done: &str, cancelled: &str) -> bool {
    status == done || status == cancelled
}

/// Spec entregue: todas as tarefas fechadas e ao menos uma concluída (RF-10, RN-05).
pub(crate) fn spec_delivered(statuses: &[String], done: &str, cancelled: &str) -> bool {
    statuses.iter().all(|s| is_closed(s, done, cancelled)) && statuses.iter().any(|s| s == done)
}

impl Statuses {
    /// Tarefa fechada pelos status configurados.
    pub(crate) fn closed(&self, status: &str) -> bool {
        is_closed(status, &self.done, &self.cancelled)
    }
}

/// Status de uma onda a partir dos status das suas tarefas.
pub(crate) fn wave_status(statuses: &[String], status: &Statuses) -> String {
    let any = |name: &String| statuses.contains(name);
    if statuses.iter().all(|s| status.closed(s)) {
        status.done.clone()
    } else if any(&status.blocked) {
        status.blocked.clone()
    } else if any(&status.queued)
        || any(&status.in_progress)
        || any(&status.awaiting_review)
        || any(&status.executed)
        || any(&status.validating)
        || any(&status.done)
    {
        status.in_progress.clone()
    } else if statuses
        .iter()
        .all(|s| *s == status.approved || *s == status.cancelled)
    {
        status.approved.clone()
    } else {
        status.pending.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statuses() -> Statuses {
        Statuses {
            pending: "pending".into(),
            approved: "approved".into(),
            queued: "queued".into(),
            in_progress: "in_progress".into(),
            awaiting_review: "awaiting_review".into(),
            executed: "executed".into(),
            validating: "validating".into(),
            blocked: "blocked".into(),
            done: "done".into(),
            cancelled: "cancelled".into(),
        }
    }

    #[test]
    fn wave_status_follows_the_task_statuses() {
        let status = statuses();
        let of = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            wave_status(&list, &status)
        };
        assert_eq!(of(&["done", "done"]), "done");
        assert_eq!(of(&["done", "blocked", "pending"]), "blocked");
        assert_eq!(of(&["approved", "in_progress"]), "in_progress");
        assert_eq!(of(&["approved", "validating"]), "in_progress");
        assert_eq!(of(&["approved", "executed"]), "in_progress");
        assert_eq!(of(&["approved", "queued"]), "in_progress");
        assert_eq!(of(&["approved", "awaiting_review"]), "in_progress");
        assert_eq!(of(&["done", "pending"]), "in_progress");
        assert_eq!(of(&["approved", "approved"]), "approved");
        assert_eq!(of(&["approved", "pending"]), "pending");
        assert_eq!(of(&["pending", "pending"]), "pending");
        assert_eq!(of(&["done", "cancelled"]), "done");
        assert_eq!(of(&["cancelled", "cancelled"]), "done");
        assert_eq!(of(&["cancelled", "approved"]), "approved");
        assert_eq!(of(&["cancelled", "pending"]), "pending");
        assert_eq!(of(&["done", "cancelled", "pending"]), "in_progress");
    }

    #[test]
    fn closed_tasks_are_done_or_cancelled() {
        assert!(is_closed("done", "done", "cancelled"));
        assert!(is_closed("cancelled", "done", "cancelled"));
        assert!(!is_closed("pending", "done", "cancelled"));
        assert!(!is_closed("blocked", "done", "cancelled"));
    }

    #[test]
    fn spec_is_delivered_with_closed_tasks_and_one_done() {
        let of = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            spec_delivered(&list, "done", "cancelled")
        };
        assert!(of(&["done", "cancelled"]));
        assert!(!of(&["cancelled", "cancelled"]));
        assert!(!of(&["done", "pending"]));
        assert!(!of(&[]));
    }
}
