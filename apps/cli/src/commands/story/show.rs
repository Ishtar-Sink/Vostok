//! Saídas de `vostok story list` e `vostok story show` (SPEC-115, RF-11 e RF-12). Só leitura.

use serde_json::{json, Value};

use crate::commands::guide::report::Report;
use crate::commands::guide::{joined_or_dash, QUERY_DONE};
use crate::commands::shown_version::version_line;

use super::content::Decision;
use super::plan_map::Criterion;
use super::proofs::{Proof, Sheet};
use super::state::{Board, Member, Standing, State};

pub(super) fn list(board: &Board) -> Report {
    let spec_id = &board.spec_id;
    let report = Report::new(list_next(board))
        .field("spec", spec_id.clone())
        .field("da_vez", board.current.clone())
        .field("historias", stories_json(board));
    if board.stories.is_empty() {
        return report.line(format!("{spec_id} não tem histórias."));
    }
    let count = match board.stories.len() {
        1 => "1 história".to_string(),
        many => format!("{many} histórias"),
    };
    let head = report.line(format!("{spec_id}: {count}"));
    let rows = board.stories.iter().map(row).fold(head, Report::line);
    rows.line(format!(
        "Da vez: {}",
        board.current.as_deref().unwrap_or("-")
    ))
}

fn row(story: &Standing) -> String {
    let record = &story.record;
    format!(
        "{}. {} {}: {}; {} de {} tarefas fechadas ({}); depende de {}",
        record.order,
        record.id,
        record.title,
        story.state.label(),
        story.closed_count(),
        story.members.len(),
        joined_or_dash(&record.tasks),
        joined_or_dash(&record.depends),
    )
}

/// A da vez; sem ela, a primeira que espera o aceite.
fn list_next(board: &Board) -> String {
    let is_ready = |story: &&Standing| story.state == State::Ready;
    let ready = || board.stories.iter().find(is_ready);
    let waiting = || ready().map(|story| story.record.id.clone());
    match board.current.clone().or_else(waiting) {
        Some(id) => format!("vostok story show {} {id}", board.spec_id),
        None => QUERY_DONE.to_string(),
    }
}

fn stories_json(board: &Board) -> Vec<Value> {
    let story = |story: &Standing| {
        let record = &story.record;
        json!({
            "id": record.id,
            "titulo": record.title,
            "ordem": record.order,
            "estado": story.state.as_str(),
            "tarefas": record.tasks,
            "fechadas": story.closed_count(),
            "total": story.members.len(),
            "depende_de": record.depends,
            "da_vez": board.current.as_ref() == Some(&record.id),
        })
    };
    board.stories.iter().map(story).collect()
}

/// O detalhe de uma história: o que ela promete, o que prova cada critério e o que ainda falta.
pub(super) fn show(board: &Board, standing: &Standing, sheet: &Sheet) -> Report {
    let lines = [
        header(&board.spec_id, standing),
        criteria_lines(standing, sheet),
        task_lines(standing),
        unseen_lines(standing, sheet),
        vec![version_line(&sheet.version)],
    ];
    let report = lines
        .concat()
        .into_iter()
        .fold(Report::new(show_next(board, standing)), Report::line);
    with_fields(report, board, standing, sheet)
}

fn header(spec_id: &str, standing: &Standing) -> Vec<String> {
    let record = &standing.record;
    let mut lines = vec![
        format!("{spec_id}/{}: {}", record.id, record.title),
        format!("Estado: {}", standing.state.label()),
        format!("Valor: {}", record.value),
    ];
    if !standing.waits_on.is_empty() {
        let waits_on = standing.waits_on.join(", ");
        lines.push(format!("À espera do aceite de: {waits_on}"));
    }
    match (standing.state, record.decisions.last()) {
        (State::Accepted, Some(last)) => {
            lines.push(format!("Aceita em: {} ({})", last.at, last.origin));
        }
        (State::Rejected, Some(last)) => lines.push(format!("Motivo da recusa: {}", last.words)),
        _ => {}
    }
    lines
}

fn criteria_lines(standing: &Standing, sheet: &Sheet) -> Vec<String> {
    let mut lines = Vec::new();
    for (position, criterion) in (1..).zip(&standing.record.criteria) {
        lines.push(criterion_line(position, criterion));
        let tests = criterion.tests.iter();
        lines.extend(tests.map(|test| format!("  {test}: {}", proofs_text(standing, sheet, test))));
    }
    lines
}

pub(super) fn criterion_line(position: usize, criterion: &Criterion) -> String {
    format!(
        "Critério {position}: Dado {}, quando {}, então {}",
        criterion.given, criterion.when, criterion.then
    )
}

fn proofs_text(standing: &Standing, sheet: &Sheet, test: &String) -> String {
    let proofs: Vec<String> = proofs_of(sheet, test)
        .map(|proof| {
            let (kind, label) = (proof.kind, proof.label());
            format!("{} {} ({kind}, {label})", proof.task, proof.id)
        })
        .collect();
    if !proofs.is_empty() {
        return proofs.join("; ");
    }
    let covering = standing.members.iter().filter(|m| m.covers.contains(test));
    let ids: Vec<String> = covering.map(|member| member.id.clone()).collect();
    format!(
        "sem evidência; tarefas que cobrem: {}",
        joined_or_dash(&ids)
    )
}

fn proofs_of<'a>(sheet: &'a Sheet, test: &'a String) -> impl Iterator<Item = &'a Proof> {
    let proofs = sheet.proofs.iter();
    proofs.filter(move |proof| proof.covers.contains(test))
}

fn task_lines(standing: &Standing) -> Vec<String> {
    let members = &standing.members;
    let open: Vec<String> = members
        .iter()
        .filter(|member| !member.closed)
        .map(|member| format!("{} ({})", member.id, member.status))
        .collect();
    let open = match open.is_empty() {
        true => String::new(),
        false => format!("; abertas: {}", open.join(", ")),
    };
    let mut lines = vec![format!(
        "Tarefas: {} de {} fechadas{open}",
        standing.closed_count(),
        members.len()
    )];
    let cancelled = members.iter().filter(|member| member.cancelled);
    lines.extend(cancelled.map(|member| {
        let covers = joined_or_dash(&member.covers);
        format!(
            "Não entregue: {} ({}): {}; cobria {covers}",
            member.id, member.title, member.cancel_reason
        )
    }));
    lines
}

/// A contagem de tudo e, abaixo, só o que nenhum critério mostrou.
fn unseen_lines(standing: &Standing, sheet: &Sheet) -> Vec<String> {
    let unseen = sheet.unseen();
    if unseen.is_empty() {
        return Vec::new();
    }
    let count = prints(unseen.len());
    let criteria = &standing.record.criteria;
    let is_shown = |proof: &Proof| criteria.iter().any(|row| proof.covers_any(&row.tests));
    let rest = unseen.into_iter().filter(|proof| !is_shown(proof));
    let mut lines = vec![format!("Para olhar depois: {count}")];
    lines.extend(rest.map(|proof| format!("  {} {} {}", proof.task, proof.id, proof.title)));
    lines
}

pub(super) fn prints(count: usize) -> String {
    match count {
        1 => "1 print".to_string(),
        many => format!("{many} prints"),
    }
}

fn show_next(board: &Board, standing: &Standing) -> String {
    let fixed = match standing.state {
        State::Cancelled => "nada a fazer: história cancelada",
        State::Accepted => "nada a fazer: história aceita",
        State::Ready => "o usuário aceita ou recusa a história",
        State::Rejected => "corrigir as tarefas abertas da história",
        State::InProgress => "concluir as tarefas abertas da história",
        State::Held | State::Planned => return waiting_next(board, standing),
    };
    fixed.to_string()
}

fn waiting_next(board: &Board, standing: &Standing) -> String {
    if let Some(before) = standing.waits_on.first() {
        return format!("vostok story show {} {before}", board.spec_id);
    }
    match &board.current {
        Some(id) if *id == standing.record.id => {
            "detalhar e executar as tarefas da história".to_string()
        }
        Some(id) => format!("nada a fazer: a vez é da {id}"),
        None => QUERY_DONE.to_string(),
    }
}

fn with_fields(report: Report, board: &Board, standing: &Standing, sheet: &Sheet) -> Report {
    let record = &standing.record;
    report
        .field("spec", board.spec_id.clone())
        .field("id", record.id.clone())
        .field("titulo", record.title.clone())
        .field("ordem", record.order)
        .field("estado", standing.state.as_str())
        .field("da_vez", board.current.as_ref() == Some(&record.id))
        .field("valor", record.value.clone())
        .field("depende_de", record.depends.clone())
        .field("espera", standing.waits_on.clone())
        .field("criterios", criteria_json(standing, sheet))
        .field("tarefas", tasks_json(standing))
        .field("evidencias", proofs_json(sheet))
        .field("para_olhar", unseen_json(sheet))
        .field("decisoes", decisions_json(standing))
        .field("versao", sheet.version.clone())
}

fn criteria_json(standing: &Standing, sheet: &Sheet) -> Vec<Value> {
    let test = |id: &String| {
        let proofs: Vec<Value> = proofs_of(sheet, id)
            .map(|proof| json!({ "tarefa": proof.task, "id": proof.id }))
            .collect();
        json!({ "id": id, "evidencias": proofs })
    };
    let criteria = standing.record.criteria.iter();
    criteria
        .map(|criterion| {
            json!({
                "dado": criterion.given,
                "quando": criterion.when,
                "entao": criterion.then,
                "testes": criterion.tests.iter().map(test).collect::<Vec<Value>>(),
            })
        })
        .collect()
}

fn tasks_json(standing: &Standing) -> Vec<Value> {
    let task = |member: &Member| {
        json!({
            "id": member.id,
            "titulo": member.title,
            "status": member.status,
            "cobre": member.covers,
            "motivo_cancelamento": member.cancel_reason,
        })
    };
    standing.members.iter().map(task).collect()
}

fn proofs_json(sheet: &Sheet) -> Vec<Value> {
    let proof = |proof: &Proof| {
        json!({
            "tarefa": proof.task,
            "id": proof.id,
            "arquivo": proof.file,
            "titulo": proof.title,
            "tipo": proof.kind,
            "cobre": proof.covers,
            "situacao": proof.situation.as_str(),
        })
    };
    sheet.proofs.iter().map(proof).collect()
}

fn unseen_json(sheet: &Sheet) -> Vec<Value> {
    let print =
        |proof: &Proof| json!({ "tarefa": proof.task, "id": proof.id, "titulo": proof.title });
    sheet.unseen().into_iter().map(print).collect()
}

fn decisions_json(standing: &Standing) -> Vec<Value> {
    let decision = |decision: &Decision| {
        json!({
            "resultado": decision.result.as_str(),
            "data": decision.at,
            "versao": decision.version,
            "origem": decision.origin,
            "palavras": decision.words,
            "tarefas": decision.tasks,
        })
    };
    standing.record.decisions.iter().map(decision).collect()
}
