//! Tarefas canceladas na finalização e no progresso do projeto (SPEC-119 RF-14).

use crate::commands::finalize::{
    awk_trim, html_escape, inline_html, metrics_lines, strip_cr, SpecMetrics,
};
use crate::commands::metrics::consumption::plural;
use crate::commands::task::{task_entries, TaskDoc};
use crate::harness::Harness;

/// Tarefa cancelada de uma spec a finalizar, com o motivo do cancelamento.
pub(crate) struct CancelledTask {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) reason: String,
}

/// IDs de um valor cru de `covers`, como `[RF-01, CT-02]`.
pub(crate) fn covers_list(raw: &str) -> Vec<String> {
    raw.replace(['[', ']'], "")
        .split(',')
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .collect()
}

/// Requisitos cobertos pelas tarefas, na ordem da primeira aparição, com as tarefas de cada um.
pub(crate) fn requirement_map(tasks: &[(String, String)]) -> Vec<(String, Vec<String>)> {
    let mut map: Vec<(String, Vec<String>)> = Vec::new();
    for (id, covers) in tasks {
        for requirement in covers_list(covers) {
            match map.iter_mut().find(|(req, _)| *req == requirement) {
                Some((_, ids)) => ids.push(id.clone()),
                None => map.push((requirement, vec![id.clone()])),
            }
        }
    }
    map
}

pub(crate) fn requirements_html(map: Vec<(String, Vec<String>)>, spec: &str) -> String {
    if map.is_empty() {
        return "<p class=\"na\">Não se aplica. Nenhum requisito coberto pelas tarefas.</p>\n"
            .to_string();
    }
    let mut out = String::from(
        "<div class=\"tw\"><table>\n<thead><tr><th>Requisito</th><th>Descrição</th><th>Tarefas</th></tr></thead>\n<tbody>\n",
    );
    for (requirement, tasks) in map {
        let chips: String = tasks
            .iter()
            .map(|task| format!("<span class=\"chip\">{}</span>", html_escape(task)))
            .collect();
        out.push_str(&format!(
            "<tr><td class=\"mono\">{}</td><td>{}</td><td>{chips}</td></tr>\n",
            html_escape(&requirement),
            inline_html(&requirement_text(spec, &requirement))
        ));
    }
    out.push_str("</tbody>\n</table></div>\n");
    out
}

/// Descrição de um requisito: a segunda célula da primeira linha cuja primeira célula é o ID.
fn requirement_text(spec: &str, requirement: &str) -> String {
    spec.lines()
        .map(strip_cr)
        .find_map(|line| {
            let cells: Vec<&str> = line.split('|').collect();
            (awk_trim(cells.get(1).copied().unwrap_or("")) == requirement)
                .then(|| awk_trim(cells.get(2).copied().unwrap_or("")).to_string())
        })
        .unwrap_or_default()
}

/// Final da linha de tarefas: `, 1 cancelada`; vazio sem canceladas.
pub(crate) fn cancelled_suffix(cancelled: usize) -> String {
    if cancelled == 0 {
        String::new()
    } else {
        format!(", {}", plural(cancelled, "cancelada", "canceladas"))
    }
}

/// Frase com os IDs que ficaram sem entrega.
pub(crate) fn undelivered_sentence(undelivered: &[String]) -> String {
    if undelivered.is_empty() {
        "IDs sem entrega por cancelamento: nenhum.".to_string()
    } else {
        format!(
            "IDs sem entrega por cancelamento: {}.",
            undelivered.join(", ")
        )
    }
}

/// Bloco das fontes com as canceladas; vazio sem canceladas.
pub(crate) fn sources_lines(cancelled: &[CancelledTask], undelivered: &[String]) -> Vec<String> {
    if cancelled.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["## Tarefas canceladas".to_string(), String::new()];
    for task in cancelled {
        lines.push(format!(
            "- {}: {} — motivo: {}",
            task.id, task.title, task.reason
        ));
    }
    lines.push(String::new());
    lines.push(undelivered_sentence(undelivered));
    lines
}

/// Bloco HTML com as canceladas; vazio sem canceladas.
pub(crate) fn cancelled_html(cancelled: &[CancelledTask], undelivered: &[String]) -> String {
    if cancelled.is_empty() {
        return String::new();
    }
    let rows: String = cancelled
        .iter()
        .map(|task| {
            format!(
                "<tr><td class=\"mono\">{}</td><td>{}</td><td>{}</td></tr>\n",
                html_escape(&task.id),
                html_escape(&task.title),
                html_escape(&task.reason)
            )
        })
        .collect();
    format!(
        "<h3>Tarefas canceladas</h3>\n<div class=\"tw\"><table>\n<thead><tr><th>Tarefa</th><th>Título</th><th>Motivo</th></tr></thead>\n<tbody>\n{rows}</tbody>\n</table></div>\n<p>{}</p>\n",
        html_escape(&undelivered_sentence(undelivered))
    )
}

/// Tarefas `done` e o total sem as canceladas, nas tarefas em andamento e nas arquivadas.
pub fn task_progress(harness: &Harness, spec_id: &str) -> (usize, usize) {
    let mut dirs = Vec::new();
    if let Ok(tasks) = harness.path("tasks") {
        dirs.push(tasks.join(spec_id));
    }
    if let Ok(archive) = harness.path("archive") {
        dirs.push(archive.join(spec_id).join("tasks"));
    }
    let cancelled = crate::commands::task_cancel::cancelled_status(harness);
    let mut done = 0;
    let mut total = 0;
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        for entry in task_entries(dir).unwrap_or_default() {
            let status = TaskDoc::at(&entry).get("status").unwrap_or_default();
            if status == cancelled {
                continue;
            }
            total += 1;
            if status == "done" {
                done += 1;
            }
        }
    }
    (done, total)
}

/// Bloco "Como foi executado": tarefas e ondas, retrabalho e volume.
pub(crate) fn execution_html(metrics: &SpecMetrics) -> String {
    let extra = cancelled_suffix(metrics.cancelled);
    let mut items = vec![if metrics.waves == 0 {
        format!("{}{extra}", plural(metrics.tasks, "tarefa", "tarefas"))
    } else {
        format!(
            "{} em {}{extra}",
            plural(metrics.tasks, "tarefa", "tarefas"),
            plural(metrics.waves, "onda", "ondas")
        )
    }];
    let lines = metrics_lines(metrics);
    if !metrics.undelivered.is_empty() {
        items.push(format!(
            "Sem entrega por cancelamento: {}",
            metrics.undelivered.join(", ")
        ));
    }
    for prefix in ["- Retrabalho: ", "- Revisão: ", "- Volume: "] {
        items.extend(
            lines
                .iter()
                .find_map(|line| line.strip_prefix(prefix))
                .map(str::to_string),
        );
    }
    let items: String = items
        .iter()
        .map(|item| format!("<li>{}</li>\n", html_escape(item)))
        .collect();
    format!("<ul class=\"facts-list\">\n{items}</ul>")
}
