//! O teste de antes pedido na hora certa: a tarefa não começa sem ele, e a que já começou recebe o
//! lembrete de gravar por que ele não existe (SPEC-135, RF-04, CB-07).

use std::path::Path;

use anyhow::{bail, Context, Result};

use super::cycle::outcome::{Outcome, StopKind};
use super::evidence_fields::evidence_lines;
use super::evidence_marks::{MarkItem, MarkList};
use super::manual_case;
use super::manual_report::{cases, CaseView};
use super::quick::task_ref::{joined, spec_of};
use super::task::{task_id_of, Tasks};

const OPENING: &str = "Estes casos comparam o antes e o depois. O teste de antes é feito agora, sem a mudança no código.";
const MARKS: &str = "Marcas: ok se aconteceu, falhou se não aconteceu, na se não se aplica.";

/// Para com código 4 no caso sem o resultado de antes; com andamento ilegível, recusa com código 1.
/// Nada é gravado.
pub(crate) fn stop_without_before(tasks: &Tasks, file: &Path) -> Result<()> {
    // sem nada a comparar, nenhum arquivo do teste manual pode impedir o início
    if !compares_before(tasks, file)? {
        return Ok(());
    }
    let task = task_id_of(file);
    let refusal = format!("a tarefa {task} não pode ser iniciada; nada foi alterado:");
    let waiting = waiting(tasks, file).with_context(|| refusal.clone())?;
    let unreadable: Vec<String> = waiting.iter().filter_map(unreadable_line).collect();
    if !unreadable.is_empty() {
        bail!("{refusal}\n{}", unreadable.join("\n"));
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let ids = joined(&spec_of(file), &task, " ");
    println!("### Teste de antes: {ids}\n\n{OPENING}\n");
    for case in &waiting {
        println!("{}\n", request(case, &ids));
    }
    println!("{MARKS}\n");
    let names: Vec<&str> = waiting.iter().map(|case| case.id.as_str()).collect();
    let reason = format!(
        "falta o teste de antes de {}; a {task} não começou e nada foi alterado",
        names.join(", ")
    );
    let next = format!("pedir ao usuário o teste de antes e, com a resposta dele, gravar cada caso com um dos comandos acima; depois, repetir vostok task start {ids} com as mesmas opções");
    Outcome::new(next)
        .stopped(StopKind::User, reason)
        .finish(false)
}

/// Lembra, na tarefa já começada, os casos sem o antes. O ajuste ou o recomeço já foi gravado: um erro
/// de leitura aqui vira aviso, para não parecer que ele falhou.
pub(crate) fn remind_missing_before(tasks: &Tasks, file: &Path) -> Result<()> {
    match reminders(tasks, file) {
        Ok(lines) => lines.iter().for_each(|line| println!("{line}")),
        Err(error) => {
            println!("Aviso: não foi possível conferir o teste de antes: {error:#}");
        }
    }
    Ok(())
}

/// Algum caso manual da tarefa tem itens em `Antes:`.
fn compares_before(tasks: &Tasks, file: &Path) -> Result<bool> {
    let content = tasks.review_content(file)?;
    let section = tasks.subsection(&content, "evidence_subsection")?;
    let manual = tasks.evidence_kinds().manual;
    let entries = tasks.evidence_entries(&content)?;
    let has_before = |name: &str| {
        let script = manual_case::read(&evidence_lines(&section, name));
        !script.before.is_empty()
    };
    let mut cases = entries.iter().filter(|entry| entry.kind == manual);
    Ok(cases.any(|entry| has_before(&entry.name)))
}

fn waiting(tasks: &Tasks, file: &Path) -> Result<Vec<CaseView>> {
    let mut found = cases(tasks, file)?;
    found.retain(CaseView::asks_before);
    Ok(found)
}

fn unreadable_line(case: &CaseView) -> Option<String> {
    let error = case.unreadable()?;
    Some(format!("{} {}: {error}", case.id, case.name))
}

/// O que o usuário testa e como gravar a resposta dele.
fn request(case: &CaseView, ids: &str) -> String {
    let command = format!("vostok task manual {ids} {}", case.id);
    let notice = case.notice();
    let notice = notice.map(|notice| format!("Aviso: {notice}.\n\n"));
    let expected: Vec<String> = before_items(case)
        .zip(&case.script.before)
        .map(|(item, text)| format!("{item}. {text}"))
        .collect();
    format!(
        "#### {}: {}\n\n{}O que se espera ver antes da mudança:\n{}\n\n- Ver os passos do teste: `{command}`\n- Gravar o resultado: `{command} --before \"{}\"`\n- Se não há como comparar: `{command} --no-before \"<motivo do usuário>\"`",
        case.id,
        case.title,
        notice.unwrap_or_default(),
        expected.join("\n"),
        blank_marks(case),
    )
}

fn reminders(tasks: &Tasks, file: &Path) -> Result<Vec<String>> {
    if !tasks.rehearsal_started(file)? {
        return Ok(Vec::new());
    }
    let task = task_id_of(file);
    let ids = joined(&spec_of(file), &task, " ");
    let line = |case: &CaseView| match unreadable_line(case) {
        Some(line) => format!("Aviso: {line}"),
        None => reminder(case, &task, &ids),
    };
    Ok(waiting(tasks, file)?.iter().map(line).collect())
}

fn reminder(case: &CaseView, task: &str, ids: &str) -> String {
    let (id, name) = (&case.id, &case.name);
    format!(
        "Aviso: {id} {name} pede o teste de antes, mas a {task} já começou e não volta. Pergunte ao usuário por que não há o antes e grave: vostok task manual {ids} {id} --no-before \"<motivo do usuário>\". Se ele testou antes da mudança, use --before \"{}\".",
        blank_marks(case)
    )
}

fn before_items(case: &CaseView) -> impl Iterator<Item = MarkItem> {
    (1..=case.script.before.len()).map(|number| MarkItem {
        list: MarkList::Before,
        number,
    })
}

/// Valor do `--before` à espera das marcas do usuário.
fn blank_marks(case: &CaseView) -> String {
    let marks: Vec<String> = before_items(case)
        .map(|item| format!("{item}:<marca>"))
        .collect();
    marks.join(",")
}
