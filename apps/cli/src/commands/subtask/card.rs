//! A ficha de uma subtarefa, o texto dos passos dela e o corte da tarefa no briefing (SPEC-136,
//! RF-07, RF-14 e RF-15).

use std::collections::BTreeMap;

use super::definition::{Proof, STEPS, SUBTASKS};
use super::out::{note_text, result_text};
use super::status::{self, TaskStage};
use super::store::{Progress, Status};

const FENCE: &str = "```";
const NO_DELIVERY: &str = "sem entrega registrada";

/// Uma linha do markdown e se ela está dentro de um bloco de código ou o delimita.
fn lines_with_code(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut in_code = false;
    text.lines().map(move |line| {
        let fence = line.trim_start().starts_with(FENCE);
        let code = in_code || fence;
        in_code ^= fence;
        (line, code)
    })
}

fn is_heading(line: &str) -> bool {
    line.starts_with("### ") || line.starts_with("## ")
}

fn step_number(line: &str) -> Option<u32> {
    line.split_once(". ")?.0.parse().ok()
}

/// Cada passo da primeira subseção "Passos", com o número e tudo o que está dentro dele.
/// Número repetido na lista junta os textos: nenhum passo some.
pub fn step_blocks(execution: &str) -> BTreeMap<u32, String> {
    let mut blocks: Vec<(u32, Vec<&str>)> = Vec::new();
    let mut inside = false;
    for (line, code) in lines_with_code(execution) {
        if !code && is_heading(line) {
            if inside {
                break;
            }
            inside = line.strip_prefix("### ").map(str::trim) == Some(STEPS);
            continue;
        }
        if !inside {
            continue;
        }
        match step_number(line).filter(|_| !code) {
            Some(number) => blocks.push((number, vec![line])),
            None => {
                if let Some((_, lines)) = blocks.last_mut() {
                    lines.push(line);
                }
            }
        }
    }
    let mut texts: BTreeMap<u32, String> = BTreeMap::new();
    for (number, lines) in blocks {
        let block = lines.join("\n").trim_end().to_string();
        texts
            .entry(number)
            .and_modify(|text| *text = format!("{text}\n{block}"))
            .or_insert(block);
    }
    texts
}

/// O passo sem o número da lista e sem o recuo que ele dá às outras linhas.
pub fn step_text(block: &str) -> String {
    let width = block.find(". ").map_or(0, |dot| dot + 2);
    let mut lines = block.lines();
    let first = lines.next().and_then(|line| line.get(width..));
    let indented = |line: &str| {
        let indent = line.len() - line.trim_start_matches(' ').len();
        line[indent.min(width)..].to_string()
    };
    let rest = lines.map(indented);
    let text: Vec<String> = first.map(String::from).into_iter().chain(rest).collect();
    text.join("\n")
}

/// Todos os dados da subtarefa na posição `index`, sem a quebra de linha no fim.
pub(crate) fn card(items: &[Progress], index: usize, task: TaskStage) -> String {
    let Progress { subtask, record } = &items[index];
    let description = Some(subtask.description.as_str()).filter(|text| !text.is_empty());
    let mut lines = vec![
        format!("### {}: {}", subtask.id, subtask.title),
        String::new(),
        format!("Status: {}", status::of(items, index, task).label()),
        format!("Descrição: {}", description.unwrap_or("-")),
        String::new(),
        "Passos:".to_string(),
        subtask.step_texts.join("\n"),
        String::new(),
    ];
    lines.extend(proof_lines(&subtask.proof));
    lines.push(format!("Antes: {}", result_text(record.before_exit)));
    lines.push(format!("Depois: {}", result_text(record.after_exit)));
    lines.extend(note_text(record).map(|note| format!("Observação: {note}")));
    let missing = match record.status {
        Status::Done => NO_DELIVERY,
        _ => "-",
    };
    let delivery = record.delivery.as_deref().unwrap_or(missing);
    lines.push(format!("Entrega: {delivery}"));
    lines.join("\n")
}

fn proof_lines(proof: &Proof) -> Vec<String> {
    match proof {
        Proof::Test {
            command,
            files,
            expected,
        } => {
            let mut lines = vec![
                format!("Teste: {command}"),
                format!("Arquivos do teste: {}", files.join(", ")),
            ];
            lines.extend(
                expected
                    .iter()
                    .map(|text| format!("Falha esperada: {text}")),
            );
            lines
        }
        Proof::Check { command, reason } => {
            vec![format!("Prova: {command}"), format!("Motivo: {reason}")]
        }
    }
}

/// Onde a linha está no corte: fora das subseções cortadas, em "Passos" ou em "Subtarefas".
#[derive(Clone, Copy)]
enum Cut {
    Kept,
    Steps { heading: usize, listed: bool },
    Subtasks,
}

/// A tarefa sem os itens de "Passos" e sem "Subtarefas"; o texto antes do passo 1 fica.
pub(crate) fn without_steps(text: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut cut = Cut::Kept;
    for (line, code) in lines_with_code(text) {
        if !code && is_heading(line) {
            cut = match line.strip_prefix("### ").map(str::trim) {
                Some(STEPS) => Cut::Steps {
                    heading: kept.len(),
                    listed: false,
                },
                Some(SUBTASKS) => Cut::Subtasks,
                _ => Cut::Kept,
            };
        } else if let Cut::Steps { heading, listed } = &mut cut {
            if !*listed && !code && step_number(line).is_some() {
                *listed = true;
                let intro = kept.iter().skip(*heading + 1);
                if intro.clone().all(|line| line.trim().is_empty()) {
                    kept.truncate(*heading);
                }
            }
        }
        match cut {
            Cut::Subtasks | Cut::Steps { listed: true, .. } => {}
            _ => kept.push(line),
        }
    }
    let mut result = kept.join("\n");
    if text.ends_with('\n') {
        result.push('\n');
    }
    result
}
