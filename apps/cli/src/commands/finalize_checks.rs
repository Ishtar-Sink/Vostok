//! Conferências da finalização: o resultado de cada critério de aceite, o limite de validações
//! seguidas com problema e o conteúdo dos três documentos (SPEC-113, RF-19 a RF-21).

use std::cmp::Reverse;
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::commands::finalize::{
    awk_trim, content_part, evidence_heading, file_name, first_line_html, html_escape,
    is_evidence_heading, numbers_html, problem_list, section_html, section_of, value_indicator,
    Finalization, COVERAGE_SECTION,
};
use crate::commands::finalize_files::remove_path;
use crate::commands::finalize_light as light;
use crate::commands::loops::{Counters, Scope};
use crate::commands::oracle::watch_list;
use crate::commands::quick::task_ref::{is_quick_id, quick_prefix};
use crate::commands::task::Tasks;
use crate::harness::Harness;
use crate::support::sha256_hex;

const FAILURE_KEY: &str = "finalize-validate";
const FAILURES_BEFORE_ASKING: usize = 3;
const DOCUMENTS: [(&str, &str); 3] = [
    ("Executivo", "executive"),
    ("Técnico", "technical"),
    ("Evidências", "evidence"),
];

/// Abre a finalização e avisa dos prints que o usuário ainda não olhou: arquivada a spec, recusar um
/// deles pede uma spec de correção.
pub(crate) fn open_warned(harness: Harness, id: &str) -> Result<Finalization> {
    let finalization = Finalization::open(harness.clone(), id)?;
    match Tasks::new(harness).and_then(|tasks| watch_list::warning(&tasks, id)) {
        Ok(Some(warning)) => println!("{warning}"),
        Ok(None) => {}
        Err(error) => eprintln!("Aviso: a lista de prints para olhar depois falhou: {error:#}"),
    }
    Ok(finalization)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CriterionResult {
    Met,
    Partial,
    NotMet,
    Pending,
}

/// IDs `CA-NN` dos critérios de aceite da spec: linhas `- [ ] CA-NN:` ou `- [x] CA-NN:`.
pub(crate) fn criterion_ids(spec: &str) -> Vec<String> {
    spec.lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("- [ ] ")
                .or_else(|| line.strip_prefix("- [x] "))?;
            let (id, _) = rest.split_once(':')?;
            let number = id.strip_prefix("CA-")?;
            (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
                .then(|| id.to_string())
        })
        .collect()
}

fn criterion_result(text: &str) -> CriterionResult {
    let text = text.trim().to_lowercase();
    if text.starts_with("não atendido") {
        CriterionResult::NotMet
    } else if text.starts_with("parcial") {
        CriterionResult::Partial
    } else if text.starts_with("atendido") {
        CriterionResult::Met
    } else {
        CriterionResult::Pending
    }
}

/// Resultado de cada critério de aceite no mapa de cobertura; `None` sem a linha dele.
pub(crate) fn criterion_results(
    spec: &str,
    coverage: &str,
) -> Vec<(String, Option<CriterionResult>)> {
    criterion_ids(spec)
        .into_iter()
        .map(|id| {
            let result = coverage.lines().find_map(|line| {
                let cells: Vec<&str> = line.split('|').collect();
                (awk_trim(cells.get(1).copied().unwrap_or("")) == id)
                    .then(|| criterion_result(cells.get(2).copied().unwrap_or("")))
            });
            (id, result)
        })
        .collect()
}

pub(crate) fn criteria_errors(spec: &str, content: &str) -> Vec<String> {
    let coverage = section_of(&content_part(content, "Evidências"), COVERAGE_SECTION);
    criterion_results(spec, &coverage)
        .into_iter()
        .filter_map(|(id, result)| match result {
            None => Some(format!("{COVERAGE_SECTION} (Evidências): falta {id}")),
            Some(CriterionResult::Pending) => Some(format!(
                "{COVERAGE_SECTION} (Evidências): {id} sem resultado; comece a coluna \"O que foi verificado\" por \"atendido\", \"parcial: motivo\" ou \"não atendido: motivo\""
            )),
            Some(_) => None,
        })
        .collect()
}

/// Valida contando as falhas seguidas com o conteúdo mudado; a finalização leve não conta.
pub(crate) fn require_counted(f: &Finalization) -> Result<()> {
    let result = f.require_valid_content();
    if light::content_is_light(f) {
        return result;
    }
    let failures = count_failures(f, result.is_err())?;
    match result {
        Err(error) if failures >= FAILURES_BEFORE_ASKING => bail!(
            "{error}\nParar: a validação falhou {FAILURES_BEFORE_ASKING} vezes seguidas com o conteúdo mudado; pergunte ao usuário antes de corrigir e validar de novo."
        ),
        other => other,
    }
}

fn count_failures(f: &Finalization, failed: bool) -> Result<usize> {
    let mut counters = Counters::open(&f.harness, &Scope::Spec(f.id.clone()));
    if !failed {
        counters.reset(FAILURE_KEY);
        counters.save();
        return Ok(0);
    }
    let version = sha256_hex(&fs::read(f.content_path()?).unwrap_or_default());
    if counters.history(FAILURE_KEY).last() != Some(&version) {
        counters.push_history(FAILURE_KEY, &version, FAILURES_BEFORE_ASKING);
        counters.save();
    }
    Ok(counters.history(FAILURE_KEY).len())
}

pub(crate) fn piece_label(index: usize, name: &str) -> String {
    format!("EV-{:02} {name}", index + 1)
}

/// Descarta os três documentos e lista o que faltou, para que nada incompleto seja arquivado.
pub(crate) fn require_complete(f: &Finalization) -> Result<()> {
    if !f.study_model() {
        return Ok(());
    }
    let mut missing = Vec::new();
    let mut paths = Vec::new();
    for (part_title, kind) in DOCUMENTS {
        let path = f.document_path(kind)?;
        missing.extend(missing_in(f, part_title, &path)?);
        paths.push(path);
    }
    if missing.is_empty() {
        return Ok(());
    }
    for path in &paths {
        remove_path(path)?;
    }
    bail!(problem_list(
        &format!(
            "os documentos de {} saíram incompletos e foram descartados; corrija o template ou o conteúdo e rode `vostok finalize build` de novo:",
            f.id
        ),
        &missing
    ))
}

fn missing_in(f: &Finalization, part_title: &str, path: &Path) -> Result<Vec<String>> {
    let document = fs::read_to_string(path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let part = f.content_part(part_title)?;
    let file = file_name(path);
    let prefix = if is_quick_id(&f.id) {
        quick_prefix().to_string()
    } else {
        f.task_setting("id.prefix")?
    };
    let mut missing: Vec<String> = missing_sections(&part, &prefix, &document)
        .into_iter()
        .map(|title| format!("{file}: seção \"## {title}\""))
        .collect();
    if part_title == "Evidências" {
        for piece in missing_pieces(f, &document)? {
            missing.push(format!("{file}: peça de {piece}"));
        }
    }
    Ok(missing)
}

fn section_titles<'a>(part: &'a str, task_prefix: &str) -> Vec<&'a str> {
    let mut fenced = false;
    let mut titles = Vec::new();
    for line in part.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && !is_evidence_heading(line, task_prefix) {
            titles.extend(line.strip_prefix("## "));
        }
    }
    titles
}

/// O trecho do documento que a seção gera; vazio quando ela não tem conteúdo a mostrar.
fn expected_fragment(part: &str, title: &str) -> String {
    match title {
        "Resultado" | "Decisão pedida" => {
            first_line_html(part, title, |text| format!(">{text}</p>"))
        }
        "Em números" => numbers_html(part),
        "Indicador de valor" => value_indicator(part).map_or_else(String::new, |[value, ..]| {
            format!("<b class=\"card-value\">{}</b>", html_escape(&value))
        }),
        _ => section_html(part, title),
    }
}

/// Cada ocorrência no documento vale para uma seção só: duas seções com o mesmo texto pedem duas.
fn missing_sections<'a>(part: &'a str, task_prefix: &str, document: &str) -> Vec<&'a str> {
    let mut expected: Vec<(&str, String)> = section_titles(part, task_prefix)
        .into_iter()
        .map(|title| (title, expected_fragment(part, title)))
        .filter(|(_, fragment)| !fragment.trim().is_empty())
        .collect();
    expected.sort_by_key(|(_, fragment)| Reverse(fragment.len()));
    let mut remaining = document.to_string();
    let mut missing = Vec::new();
    for (title, fragment) in expected {
        match remaining.find(&fragment) {
            Some(at) => remaining.replace_range(at..at + fragment.len(), ""),
            None => missing.push(title),
        }
    }
    missing
}

fn missing_pieces(f: &Finalization, document: &str) -> Result<Vec<String>> {
    let mut missing = Vec::new();
    for task in &f.tasks {
        let marker = format!("data-panel=\"{}\">", task.id().to_ascii_lowercase());
        let panel = document
            .split_once(&marker)
            .and_then(|(_, rest)| rest.split("<section class=\"panel\"").next())
            .unwrap_or_default();
        for (index, (name, _)) in f.evidence_items(task)?.into_iter().enumerate() {
            if !panel.contains(&html_escape(&piece_label(index, &name))) {
                let heading = evidence_heading(&task.id(), index, &name);
                missing.push(heading.trim_start_matches("## ").to_string());
            }
        }
    }
    Ok(missing)
}
