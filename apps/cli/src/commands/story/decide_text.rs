//! Saídas de `vostok story accept` e `vostok story reject` (SPEC-115, RF-19 e RF-21).

use crate::commands::guide::joined_or_dash;
use crate::commands::guide::report::Report;

use super::closing::Closing;
use super::content::Origin;
use super::decide::{Accepted, Rejected};
use super::show::prints;

pub(super) fn accepted(spec_id: &str, sto_id: &str, done: &Accepted) -> Report {
    let lines = if done.repeated {
        repeated_lines(spec_id, sto_id, done)
    } else {
        accepted_lines(spec_id, sto_id, done)
    };
    report(spec_id, lines)
}

fn accepted_lines(spec_id: &str, sto_id: &str, done: &Accepted) -> Vec<String> {
    let origin = &done.decision.origin;
    let mut lines = vec![format!(
        "Aceite gravado: {spec_id}/{sto_id} ({}), versão {}, origem {origin}.",
        done.title, done.version
    )];
    if done.unseen > 0 {
        lines.push(format!(
            "Para olhar depois: {}; veja: vostok task oracle list {spec_id}",
            prints(done.unseen)
        ));
    }
    if !done.released.is_empty() {
        lines.push(format!(
            "Histórias liberadas: {}.",
            done.released.join(", ")
        ));
    }
    lines.push(closing_line(spec_id, &done.closing));
    lines
}

fn repeated_lines(spec_id: &str, sto_id: &str, done: &Accepted) -> Vec<String> {
    let (at, origin) = (&done.decision.at, &done.decision.origin);
    let first = format!("{spec_id}/{sto_id} já foi aceita em {at} ({origin})");
    if done.marked {
        return vec![
            format!("{first}; faltava só marcar a spec."),
            closing_line(spec_id, &done.closing),
        ];
    }
    vec![format!("{first}; nada foi gravado.")]
}

fn closing_line(spec_id: &str, closing: &Closing) -> String {
    match closing {
        Closing::OpenTasks(open) => {
            let open = joined_or_dash(open);
            format!("Tarefas de {spec_id} ainda não concluídas: {open}.")
        }
        Closing::Waiting(stories) => {
            format!("Faltam aceites em {spec_id}: {}.", stories.join(", "))
        }
        Closing::Implemented(status) => format!("{spec_id} marcada como '{status}'."),
    }
}

pub(super) fn rejected(spec_id: &str, sto_id: &str, done: &Rejected) -> Report {
    let origin = Origin::Chat.as_str();
    let mut lines = vec![format!(
        "Recusa gravada: {spec_id}/{sto_id} ({}), origem {origin}.",
        done.title
    )];
    lines.extend(done.changes.iter().cloned());
    report(spec_id, lines)
}

fn report(spec_id: &str, lines: Vec<String>) -> Report {
    let next = Report::new(format!("vostok spec next {spec_id}"));
    lines.into_iter().fold(next, Report::line)
}
