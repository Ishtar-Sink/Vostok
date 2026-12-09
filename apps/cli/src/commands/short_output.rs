//! Formato curto dos comandos de confirmação e da busca na memória, e a saída de hoje com --detalhe (SPEC-106 RF-20 a RF-22).

use std::path::Path;

use super::loops::{self, Counters, Loop, Scope};
use super::spec::brake_summary;
use crate::harness::Harness;

/// Tamanho máximo, em caracteres, do trecho de uma linha curta.
pub(crate) const SNIPPET_MAX: usize = 160;
/// Opção que devolve a saída inteira de hoje.
pub(crate) const DETAIL_FLAG: &str = "--detalhe";
/// Campos de controle de uma entrada da memória, que não servem de trecho.
const META_FIELDS: [&str; 6] = ["Data", "Status", "Tags", "Origem", "Contexto", "Categoria"];

/// Primeira linha de `text`, com no máximo `SNIPPET_MAX` caracteres.
pub(crate) fn cut(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(SNIPPET_MAX)
        .collect()
}

/// `path` relativo a `root`; sem prefixo comum, o caminho inteiro.
pub(crate) fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// `path` relativo à pasta que contém o harness (a raiz do projeto).
pub(crate) fn from_project(path: &Path, harness_root: &Path) -> String {
    relative(path, harness_root.parent().unwrap_or(harness_root))
}

/// Texto do erro de uma spec que não pode ser aprovada: um problema por impedimento; `unchanged`
/// diz que nada foi alterado (o `spec approve approve`).
pub(crate) fn refusal(
    spec_id: &str,
    file: &Path,
    harness_root: &Path,
    list: &[String],
    detalhe: bool,
    unchanged: bool,
) -> String {
    let path = from_project(file, harness_root);
    let problems: Vec<Problem> = list
        .iter()
        .map(|line| Problem {
            id: spec_id.to_string(),
            path: path.clone(),
            message: line.clone(),
            line: line.clone(),
        })
        .collect();
    let tail = if unchanged { "; nada foi alterado" } else { "" };
    let header = format!("a spec {spec_id} não pode ser aprovada{tail}");
    self::problems(&header, "spec", &problems, detalhe)
}

/// Um problema de uma confirmação: o item, o arquivo, o motivo e a linha de hoje.
pub(crate) struct Problem {
    pub id: String,
    pub path: String,
    pub message: String,
    pub line: String,
}

/// Texto do erro de uma confirmação recusada: com `detalhe`, o texto de hoje; sem, a contagem e
/// uma linha por problema.
pub(crate) fn problems(header: &str, noun: &str, list: &[Problem], detalhe: bool) -> String {
    if detalhe {
        let lines: Vec<&str> = list.iter().map(|problem| problem.line.as_str()).collect();
        return format!("{header}:\n{}", lines.join("\n"));
    }
    let mut ids: Vec<&str> = list.iter().map(|problem| problem.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    let lines: Vec<String> = list
        .iter()
        .map(|problem| {
            format!(
                "- {} {}: {}",
                problem.id,
                problem.path,
                cut(&problem.message)
            )
        })
        .collect();
    format!(
        "{header}; problemas: {} em {} {noun}; rode de novo com --detalhe para o texto inteiro.\n{}",
        list.len(),
        ids.len(),
        lines.join("\n")
    )
}

/// Resultado numa linha: `head: N (A, B).`
pub(crate) fn listed(head: &str, ids: &[String]) -> String {
    format!("{head}: {} ({}).", ids.len(), ids.join(", "))
}

/// Itens `- [x] ` da seção `heading`, pela mesma regra de seção do `mark_checkboxes`.
pub(crate) fn checked_count(text: &str, heading: &str) -> usize {
    let mut inside = false;
    let mut count = 0;
    for line in text.lines() {
        if line.starts_with('#') {
            inside = line.trim_end() == heading;
        } else if inside && line.starts_with("- [x] ") {
            count += 1;
        }
    }
    count
}

/// Linha do `task mark-criteria`; sem `detalhe`, acrescenta o total marcado.
pub(crate) fn criteria(
    task: &str,
    listed: &str,
    checked: usize,
    total: usize,
    detalhe: bool,
) -> String {
    let line = format!("Critérios marcados em {task}: {listed}.");
    if detalhe {
        line
    } else {
        format!("{line} Total: {checked} de {total} marcados.")
    }
}

/// Saída do `spec autonomy next` com um portão: `Próximo:` e `Motivo:` sempre inteiros; sem
/// `detalhe`, cada item `- ` do bloco de voltas é cortado.
pub(crate) fn next_gate(next: &str, reason: &str, block: &str, detalhe: bool) -> String {
    let mut text = format!("Próximo: {next}\nMotivo: {reason}\n");
    if detalhe {
        text.push_str(block);
        return text;
    }
    for line in block.lines() {
        if line.starts_with("- ") {
            text.push_str(&cut(line));
        } else {
            text.push_str(line);
        }
        text.push('\n');
    }
    text
}

/// Uma linha por entrada da busca: `ID: título | trecho`; a linha `Entradas omitidas:` fica no fim.
pub(crate) fn memory(full: &str, detalhe: bool) -> String {
    if detalhe {
        return full.to_string();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut omitted = None;
    let mut entry: Option<(String, Option<String>, Option<String>)> = None;
    let mut close = |entry: &mut Option<(String, Option<String>, Option<String>)>| {
        if let Some((head, field, body)) = entry.take() {
            let snippet = field.or(body).unwrap_or_default();
            lines.push(format!("{head} | {snippet}"));
        }
    };
    for line in full.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            close(&mut entry);
            entry = Some((head.to_string(), None, None));
        } else if line.starts_with("Entradas omitidas:") {
            omitted = Some(line.to_string());
        } else if let Some((_, field, body)) = entry.as_mut() {
            if let Some((name, value)) = line
                .strip_prefix("- **")
                .and_then(|rest| rest.split_once(":** "))
            {
                if field.is_none() && !META_FIELDS.contains(&name) {
                    *field = Some(cut(value));
                }
            } else if body.is_none()
                && !line.trim().is_empty()
                && !line.starts_with('#')
                && !line.starts_with('>')
                && !line.starts_with("- **")
            {
                *body = Some(cut(line));
            }
        }
    }
    close(&mut entry);
    lines.extend(omitted);
    lines.join("\n")
}

/// Tira dos termos o `--detalhe` (o clap o toma como termo depois deles) e diz se havia algum.
pub(crate) fn take_detail(terms: &mut Vec<String>) -> bool {
    let before = terms.len();
    terms.retain(|term| term != DETAIL_FLAG);
    terms.len() != before
}

/// Aviso de um comando de `dashdash_commands`.
pub(crate) fn dashdash_warning(task: &str, command: &str) -> String {
    format!("Aviso: {task}: o comando '{command}' passa argumentos depois de '--' para o script; confira se o filtro é aplicado")
}

/// Aviso de um comando de `grep_pipefail_commands`.
pub(crate) fn grep_pipefail_warning(task: &str, command: &str) -> String {
    format!("Aviso: {task}: o comando '{command}' sai com erro sob pipefail quando o grep não acha nada; acrescente '|| true' ou use 'grep -c'")
}

/// Linha de uma evidência com tempo-limite acima do padrão.
pub(crate) fn timeout_line(task: &str, name: &str, seconds: u64, default: u64) -> String {
    let limit = if seconds == 0 {
        "sem tempo-limite".to_string()
    } else {
        format!("com tempo-limite de {seconds} s")
    };
    format!("- {task}: {name} {limit} (padrão {default} s)")
}

/// Imprime o resultado sem as quebras de linha finais, ou o aviso de busca vazia.
pub(crate) fn print_or_empty(output: &str) {
    let output = output.trim_end_matches('\n');
    if output.is_empty() {
        println!("Nenhuma entrada encontrada.");
    } else {
        println!("{output}");
    }
}

/// Portão `parar-e-perguntar` do freio de emergência, com o motivo e o resumo das voltas do aval.
pub(crate) fn park_gate(
    harness: &Harness,
    spec_id: &str,
    gate: &str,
    brake: &Loop,
    since: &str,
) -> String {
    let scope = Scope::Spec(spec_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    counters.set_text(
        loops::LAST_GATE_KEY,
        &format!("parar-e-perguntar {spec_id}"),
    );
    counters.save();
    let brake_at = loops::limits(harness)
        .brake_at(brake.signal)
        .unwrap_or(brake.count);
    format!(
        "Próximo: parar-e-perguntar {spec_id}\nMotivo: freio de emergência: {} em {} chegou a {} de {} (freio em {brake_at}); o portão seria {gate}\n{}",
        brake.signal.key(),
        brake.target,
        brake.count,
        brake.limit,
        loops::block_for(harness, &scope, &brake_summary(harness, &scope, since))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_keeps_160_characters() {
        let long = "á".repeat(200);
        assert_eq!(cut(&long).chars().count(), 160);
        assert_eq!(cut("a\nb"), "a");
    }

    #[test]
    fn next_gate_cuts_only_the_loop_items() {
        let reason = "m".repeat(200);
        let item = format!("- {}", "i".repeat(198));
        let block = format!("## Voltas detectadas\n{item}\n");
        let short = next_gate("approve-spec SPEC-001", &reason, &block, false);
        assert!(short.contains(&format!("Motivo: {reason}\n")));
        let cut_item = short.lines().find(|line| line.starts_with("- ")).unwrap();
        assert_eq!(cut_item.chars().count(), 160);
        let detail = next_gate("approve-spec SPEC-001", &reason, &block, true);
        assert!(detail.ends_with(&block));
    }

    #[test]
    fn memory_line_uses_the_first_content_field() {
        let full = "> Termos encontrados: 1 de 1\n\n## DEC-001: Nome\n\n- **Data:** 2026-01-01\n- **Status:** ativa\n- **Decisão:** Usar Rust\n- **Motivo:** rápido\n\n\nEntradas omitidas: 2. Use termos.\n";
        assert_eq!(
            memory(full, false),
            "DEC-001: Nome | Usar Rust\nEntradas omitidas: 2. Use termos."
        );
    }

    #[test]
    fn take_detail_removes_the_trailing_flag() {
        let mut terms = vec!["comum".to_string(), "--detalhe".to_string()];
        assert!(take_detail(&mut terms));
        assert_eq!(terms, ["comum"]);
        assert!(!take_detail(&mut terms));
    }
}
