//! Resultado de cada teste na saída de um comando, pelos marcadores de `tasks.yml` (SPEC-130).

use std::collections::BTreeMap;
use std::path::Path;

use super::task::inline_list;
use crate::support::{config_get, config_list};

const PASS_MARKS: &[&str] = &["... ok", "✓", "PASSED"];
const FAIL_MARKS: &[&str] = &["... FAILED", "✗", "×", "FAILED"];
const SKIP_MARKS: &[&str] = &["... ignored", "↓", "SKIPPED"];
/// Começo dos marcadores que o cargo separa do nome quando o teste imprime algo.
const DOTS: &str = "... ";
const TEST_PREFIX: &str = "test ";
const SHOULD_PANIC: &str = " - should panic";
const COMMAND_PREFIX: &str = "$ ";
const ESCAPE: char = '\u{1b}';

/// Do melhor para o pior: num nome repetido vale o maior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    Passed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub name: String,
    pub outcome: Outcome,
}

/// Textos que marcam o teste que passou, o que falhou e o que foi pulado.
pub struct TestMarks {
    pass: Vec<String>,
    fail: Vec<String>,
    skip: Vec<String>,
}

/// Marcador achado numa linha.
struct Found<'m> {
    at: usize,
    mark: &'m str,
    outcome: Outcome,
}

impl TestMarks {
    /// Chave ausente vale a do pacote, porque projetos antigos não a têm; lista vazia desliga.
    pub fn read(tasks_yml: &Path) -> TestMarks {
        TestMarks {
            pass: marks_at(tasks_yml, "test_pass_marks", PASS_MARKS),
            fail: marks_at(tasks_yml, "test_fail_marks", FAIL_MARKS),
            skip: marks_at(tasks_yml, "test_skip_marks", SKIP_MARKS),
        }
    }

    fn all(&self) -> impl Iterator<Item = (&str, Outcome)> {
        [
            (&self.pass, Outcome::Passed),
            (&self.skip, Outcome::Skipped),
            (&self.fail, Outcome::Failed),
        ]
        .into_iter()
        .flat_map(|(marks, outcome)| marks.iter().map(move |mark| (mark.as_str(), outcome)))
    }
}

fn marks_at(tasks_yml: &Path, key: &str, package: &[&str]) -> Vec<String> {
    let configured = match config_get(tasks_yml, key) {
        Ok(value) if value.is_empty() => config_list(tasks_yml, key).ok(),
        Ok(value) => Some(inline_list(&value)),
        Err(_) => None,
    };
    configured
        .unwrap_or_else(|| package.iter().map(|mark| mark.to_string()).collect())
        .into_iter()
        .filter(|mark| !mark.is_empty())
        .collect()
}

/// Um item por linha de resultado, na ordem da saída.
pub fn read_results(output: &str, marks: &TestMarks) -> Vec<TestResult> {
    let mut results = Vec::new();
    let mut open: Option<String> = None;
    for raw in output.lines() {
        let plain = without_colors(raw);
        let line = plain.trim();
        if line.starts_with(COMMAND_PREFIX) {
            continue;
        }
        if let Some(outcome) = lone_mark(line, marks) {
            results.extend(open.take().map(|name| TestResult { name, outcome }));
            continue;
        }
        if let Some(name) = opened_test(line, marks) {
            open = Some(name);
            continue;
        }
        results.extend(line_result(line, marks));
    }
    results
}

/// Resultado por nome completo; o nome repetido fica com o pior.
pub fn by_name(results: &[TestResult]) -> BTreeMap<String, Outcome> {
    let mut names: BTreeMap<String, Outcome> = BTreeMap::new();
    for result in results {
        names
            .entry(result.name.clone())
            .and_modify(|kept| *kept = (*kept).max(result.outcome))
            .or_insert(result.outcome);
    }
    names
}

/// Pior resultado do teste citado pelo nome inteiro ou pelo final dele; `None` é ausente.
pub fn outcome_of(results: &[TestResult], wanted: &str) -> Option<Outcome> {
    results
        .iter()
        .filter(|result| is_whole_name(&result.name, wanted))
        .map(|result| result.outcome)
        .max()
}

fn is_whole_name(name: &str, wanted: &str) -> bool {
    !wanted.is_empty()
        && name.strip_suffix(wanted).is_some_and(|before| {
            before.is_empty() || before.ends_with("::") || before.ends_with(" > ")
        })
}

fn without_colors(line: &str) -> String {
    let mut plain = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(character) = chars.next() {
        if character != ESCAPE {
            plain.push(character);
        } else if chars.next() == Some('[') {
            chars.by_ref().find(|end| ('@'..='~').contains(end));
        }
    }
    plain
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// O marcador na posição `at` da linha é uma palavra inteira.
fn is_whole_mark(line: &str, at: usize, mark: &str) -> bool {
    let before = line[..at].chars().next_back();
    let after = line[at + mark.len()..].chars().next();
    let glued = |edge: Option<char>, neighbor: Option<char>| {
        edge.is_some_and(is_word) && neighbor.is_some_and(is_word)
    };
    !glued(mark.chars().next(), before) && !glued(mark.chars().next_back(), after)
}

/// Primeiro marcador inteiro da linha; no empate, o mais longo.
fn find_mark<'m>(line: &str, marks: &'m TestMarks) -> Option<Found<'m>> {
    marks
        .all()
        .filter_map(|(mark, outcome)| {
            line.match_indices(mark)
                .map(|(at, _)| at)
                .find(|at| is_whole_mark(line, *at, mark))
                .map(|at| Found { at, mark, outcome })
        })
        .min_by_key(|found| (found.at, std::cmp::Reverse(found.mark.len())))
}

/// Linha que é só o resultado de um teste aberto antes.
fn lone_mark(line: &str, marks: &TestMarks) -> Option<Outcome> {
    marks
        .all()
        .find(|(mark, _)| mark.strip_prefix(DOTS).unwrap_or(mark) == line)
        .map(|(_, outcome)| outcome)
}

/// Nome do teste do cargo cujo resultado sai numa linha adiante, depois do que ele imprime.
fn opened_test(line: &str, marks: &TestMarks) -> Option<String> {
    let rest = line.strip_prefix(TEST_PREFIX)?;
    let at = rest.find(" ...")?;
    let name = &rest[..at];
    let name = name.strip_suffix(SHOULD_PANIC).unwrap_or(name);
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    let dots = &rest[at + 1..];
    let finished = marks
        .all()
        .any(|(mark, _)| dots.starts_with(mark) && is_whole_mark(dots, 0, mark));
    (!finished).then(|| name.to_string())
}

fn line_result(line: &str, marks: &TestMarks) -> Option<TestResult> {
    let found = find_mark(line, marks)?;
    let name = name_around(line, &found);
    is_test_name(&name, found.mark).then_some(TestResult {
        name,
        outcome: found.outcome,
    })
}

fn is_letters(mark: &str) -> bool {
    mark.chars().all(char::is_alphabetic)
}

/// Nome antes do marcador ou, sem texto ali, depois dele.
fn name_around(line: &str, found: &Found) -> String {
    let before = without_blocks(&line[..found.at]);
    if !before.is_empty() {
        let name = before.strip_prefix(TEST_PREFIX).unwrap_or(before);
        return without_tail(name).to_string();
    }
    let mut name = without_blocks(&line[found.at + found.mark.len()..]);
    if is_letters(found.mark) {
        name = name.split_once(" - ").map_or(name, |(name, _)| name);
    }
    without_tail(name).to_string()
}

/// Tira das pontas os blocos soltos entre colchetes, como `[ 50%]`; o de `soma[1]` é do nome.
fn without_blocks(text: &str) -> &str {
    let mut text = text.trim();
    while let Some(end) = text.strip_prefix('[').and_then(|rest| rest.find(']')) {
        let rest = &text[end + 2..];
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            break;
        }
        text = rest.trim_start();
    }
    while let Some(start) = text.strip_suffix(']').and_then(|rest| rest.rfind('[')) {
        let rest = &text[..start];
        if !rest.is_empty() && !rest.ends_with(char::is_whitespace) {
            break;
        }
        text = rest.trim_end();
    }
    text
}

fn without_tail(name: &str) -> &str {
    let name = without_duration(name.trim());
    name.strip_suffix(SHOULD_PANIC).unwrap_or(name).trim_end()
}

fn without_duration(name: &str) -> &str {
    let cut = if name.ends_with(')') {
        name.rfind(" (")
    } else {
        name.rfind(char::is_whitespace)
    };
    match cut {
        Some(at) if is_duration(name[at..].trim()) => name[..at].trim_end(),
        _ => name,
    }
}

/// `3ms`, `1.2s`, `(0.00s)` ou `(5 ms)`.
fn is_duration(text: &str) -> bool {
    let inner = text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(text);
    let Some(value) = inner.strip_suffix("ms").or_else(|| inner.strip_suffix('s')) else {
        return false;
    };
    let value = value.trim_end();
    value.starts_with(|first: char| first.is_ascii_digit()) && value.parse::<f64>().is_ok()
}

fn is_test_name(name: &str, mark: &str) -> bool {
    let named = !name.is_empty() && !name.ends_with(':') && !is_file_summary(name);
    let single = !name.contains(char::is_whitespace) || name.contains("::");
    named && (single || !is_letters(mark))
}

/// Linha de arquivo do Vitest: termina em `(3 tests)` ou `(3 tests | 1 skipped)`.
fn is_file_summary(name: &str) -> bool {
    let Some(inner) = name
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once('('))
        .map(|(_, inner)| inner)
    else {
        return false;
    };
    let count = inner.split(" | ").next().unwrap_or(inner);
    count
        .strip_suffix(" tests")
        .or_else(|| count.strip_suffix(" test"))
        .is_some_and(|number| number.parse::<usize>().is_ok())
}
