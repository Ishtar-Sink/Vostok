//! O que piorou entre o baseline e a saída atual de um comando, na tarefa do fluxo novo (SPEC-130).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use super::task::{recorded_exit_code, without_ignored};
use super::task_flow::is_lean;
use super::test_results::{by_name, read_results, Outcome, TestMarks};
use crate::harness::Harness;

/// Nomes de teste citados por motivo; os demais viram contagem.
const SHOWN_NAMES: usize = 10;
/// Linhas `$ comando` e `exit: N` que `recorded_run` grava antes da saída.
const HEADER_LINES: usize = 2;

/// Saídas gravadas do mesmo comando, antes e depois, e os trechos a ignorar na contagem.
pub(crate) struct Records<'a> {
    pub(crate) before: &'a [u8],
    pub(crate) after: &'a [u8],
    pub(crate) ignore: &'a [String],
}

pub(crate) enum Verdict {
    /// Um motivo por linha.
    Worse(String),
    Noted(String),
}

/// Diferenças que não param a tarefa e vão para o registro (RF-19).
#[derive(Default)]
pub(crate) struct Others {
    items: Vec<OtherChange>,
}

struct OtherChange {
    number: usize,
    command: String,
    note: String,
}

impl Others {
    pub(crate) fn add(&mut self, number: usize, command: &str, note: &str) {
        self.items.push(OtherChange {
            number,
            command: command.to_string(),
            note: note.to_string(),
        });
    }

    pub(crate) fn detail(&self) -> String {
        if self.items.is_empty() {
            return String::new();
        }
        let notes: Vec<String> = self
            .items
            .iter()
            .map(|item| format!("[{}] {}", item.number, item.note))
            .collect();
        format!(
            "; {} com diferença sem piora: {}",
            notes.len(),
            notes.join("; ")
        )
    }

    pub(crate) fn lines(&self) -> String {
        self.items
            .iter()
            .map(|item| format!("- [{}] {}: {}\n", item.number, item.command, item.note))
            .collect()
    }
}

/// Marcadores de teste da tarefa nova; `None` na antiga, que segue a regra do acréscimo.
pub(crate) fn marks_for(harness: &Harness, task: &Path) -> Result<Option<TestMarks>> {
    Ok(is_lean(task)?.then(|| TestMarks::read(&harness.config_file("tasks.yml"))))
}

pub(crate) fn judge(records: &Records, marks: &TestMarks) -> Verdict {
    let tests = TestChanges::between(
        &outcomes(records.before, marks),
        &outcomes(records.after, marks),
    );
    let codes = (
        recorded_exit_code(records.before),
        recorded_exit_code(records.after),
    );
    let mut reasons = Vec::new();
    if codes.0 == Some(0) && codes.1 != Some(0) {
        reasons.push(code_change(codes));
    }
    for (label, names) in [("falhou", &tests.failed), ("sumiu", &tests.gone)] {
        if !names.is_empty() {
            reasons.push(format!("teste que {label}: {}", listed(names)));
        }
    }
    if reasons.is_empty() {
        Verdict::Noted(summary(records, codes, &tests))
    } else {
        Verdict::Worse(reasons.join("\n"))
    }
}

/// Lidos da saída inteira: um trecho ignorado poderia esconder o sumiço de um teste.
fn outcomes(record: &[u8], marks: &TestMarks) -> BTreeMap<String, Outcome> {
    by_name(&read_results(&String::from_utf8_lossy(record), marks))
}

#[derive(Default)]
struct TestChanges {
    failed: Vec<String>,
    gone: Vec<String>,
    skipped: Vec<String>,
    new: usize,
}

impl TestChanges {
    /// Só o teste que passava no baseline pode piorar (CB-01).
    fn between(
        before: &BTreeMap<String, Outcome>,
        after: &BTreeMap<String, Outcome>,
    ) -> TestChanges {
        let mut changes = TestChanges {
            new: after
                .keys()
                .filter(|name| !before.contains_key(*name))
                .count(),
            ..TestChanges::default()
        };
        let passing = before
            .iter()
            .filter(|(_, outcome)| **outcome == Outcome::Passed);
        for (name, _) in passing {
            let list = match after.get(name) {
                Some(Outcome::Passed) => continue,
                Some(Outcome::Failed) => &mut changes.failed,
                Some(Outcome::Skipped) => &mut changes.skipped,
                None => &mut changes.gone,
            };
            list.push(name.clone());
        }
        changes
    }
}

fn listed(names: &[String]) -> String {
    let shown = names[..names.len().min(SHOWN_NAMES)].join(", ");
    match names.len().saturating_sub(SHOWN_NAMES) {
        0 => shown,
        rest => format!("{shown} e mais {rest}"),
    }
}

fn code_change(codes: (Option<i32>, Option<i32>)) -> String {
    let text = |code: Option<i32>| code.map_or("desconhecido".to_string(), |code| code.to_string());
    format!("código de saída: {} -> {}", text(codes.0), text(codes.1))
}

fn summary(records: &Records, codes: (Option<i32>, Option<i32>), tests: &TestChanges) -> String {
    let mut parts = Vec::new();
    if codes.0 != codes.1 {
        parts.push(code_change(codes));
    }
    if tests.new > 0 {
        parts.push(format!("{} teste(s) novo(s)", tests.new));
    }
    if !tests.skipped.is_empty() {
        parts.push(format!(
            "{} teste(s) agora pulado(s): {}",
            tests.skipped.len(),
            listed(&tests.skipped)
        ));
    }
    let (added, removed) = line_changes(records);
    if added > 0 {
        parts.push(format!("{added} linha(s) nova(s)"));
    }
    if removed > 0 {
        parts.push(format!("{removed} linha(s) a menos"));
    }
    if parts.is_empty() {
        return "mesmas linhas em outra ordem".to_string();
    }
    parts.join(", ")
}

/// Linhas que entraram e que saíram, sem contar a troca de ordem (CB-04).
fn line_changes(records: &Records) -> (usize, usize) {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for (record, step) in [(records.after, 1), (records.before, -1)] {
        let text = String::from_utf8_lossy(record);
        let body: String = text.split_inclusive('\n').skip(HEADER_LINES).collect();
        let kept = without_ignored(body.as_bytes(), records.ignore);
        for line in String::from_utf8_lossy(&kept).lines() {
            *counts.entry(line.to_string()).or_default() += step;
        }
    }
    counts
        .values()
        .fold((0, 0), |(added, removed), count| match count {
            0.. => (added + count.unsigned_abs() as usize, removed),
            _ => (added, removed + count.unsigned_abs() as usize),
        })
}

/// Linhas novas de uma saída que só cresceu: as duas primeiras linhas (`$ comando` e `exit: N`)
/// iguais e as linhas de antes presentes na saída atual, na mesma ordem. `None` quando algo de
/// antes sumiu, mudou ou trocou de ordem.
pub(crate) fn added_lines(expected: &[u8], current: &[u8]) -> Option<Vec<String>> {
    let expected = String::from_utf8_lossy(expected);
    let current = String::from_utf8_lossy(current);
    let before: Vec<&str> = expected.lines().collect();
    let after: Vec<&str> = current.lines().collect();
    if before.len() < 2 || after.len() < 2 || before[..2] != after[..2] {
        return None;
    }
    let mut pending = before[2..].iter().peekable();
    let mut added = Vec::new();
    for line in &after[2..] {
        if pending.peek() == Some(&line) {
            pending.next();
        } else {
            added.push(line.to_string());
        }
    }
    pending.peek().is_none().then_some(added)
}

/// A linha contém algum texto de alerta, sem diferenciar maiúsculas.
pub(crate) fn has_alert(line: &str, alerts: &[String]) -> bool {
    let line = line.to_lowercase();
    alerts
        .iter()
        .any(|alert| line.contains(&alert.to_lowercase()))
}
