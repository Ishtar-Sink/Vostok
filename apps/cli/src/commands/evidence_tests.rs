//! Evidência decidida pelo resultado dos testes citados no subitem `Testes` (SPEC-130).

use std::path::Path;

use anyhow::Result;

use super::evidence_fields::{self, evidence_lines, fields_of};
use super::manual_case;
use super::oracle::definition::{self, Scope};
use super::task::{parse_evidence_entries, EvidenceEntry, EvidenceKinds};
use super::task_flow::content_is_lean;
use super::test_results::{outcome_of, read_results, Outcome, TestMarks, TestResult};
use crate::harness::Harness;
use crate::support::{
    config_get, evidence_subitem, is_indented, markdown_subsection, snippets_of, EvidenceFields,
};

pub(crate) const TESTS_FIELD: &str = "Testes";
const TITLE_FIELD: &str = "Título";
/// `Mostra` vale no lugar dele.
const PROOF_FIELD: &str = "Prova";
const SNIPPET_FIELD: &str = "Trecho";
pub(crate) const COVERS_FIELD: &str = "Cobre";
const NO_TESTS: &str = "nenhum teste reconhecido; confira test_pass_marks em config/tasks.yml";

/// Onde os subitens são conferidos: a seção citada nas mensagens e se a falta de campo é cobrada.
struct Check<'c> {
    section: &'c str,
    require: bool,
}

/// Nomes dos testes entre crases do subitem.
pub(crate) fn cited(value: &str) -> Vec<String> {
    snippets_of(value)
}

/// Só nomes entre crases e vírgulas: um nome sem crases sairia da conferência sem aviso.
fn is_name_list(value: &str) -> bool {
    let parts: Vec<&str> = value.split('`').collect();
    let closed = parts.len() % 2 == 1;
    let only_commas = parts
        .iter()
        .step_by(2)
        .all(|outside| outside.chars().all(|c| c == ',' || c.is_whitespace()));
    let named = parts
        .iter()
        .skip(1)
        .step_by(2)
        .all(|name| !name.trim().is_empty());
    parts.len() > 1 && closed && only_commas && named
}

/// Problemas dos testes citados na saída do comando; vazio quando todos passaram.
pub(crate) fn result_problems(cited: &[String], output: &str, marks: &TestMarks) -> Vec<String> {
    let results = read_results(output, marks);
    let mut problems: Vec<String> = cited_results(cited, &results)
        .into_iter()
        .filter_map(|(name, outcome)| match outcome {
            Some(Outcome::Passed) => None,
            Some(Outcome::Failed) => Some(format!("o teste `{name}` falhou")),
            Some(Outcome::Skipped) => Some(format!("o teste `{name}` foi pulado")),
            None => Some(format!("o teste `{name}` não aparece na saída")),
        })
        .collect();
    if results.is_empty() && !problems.is_empty() {
        problems.push(NO_TESTS.to_string());
    }
    problems
}

/// Resultado de cada teste citado; `None` é o que não aparece na saída.
pub(crate) fn cited_results<'c>(
    cited: &'c [String],
    results: &[TestResult],
) -> Vec<(&'c String, Option<Outcome>)> {
    cited
        .iter()
        .map(|name| (name, outcome_of(results, name)))
        .collect()
}

/// Uma linha por teste citado sem sucesso, nas evidências que têm saída.
pub(crate) fn failures(
    entries: &[EvidenceEntry],
    outputs: &[(String, Vec<u8>)],
    tasks_yml: &Path,
) -> String {
    let marks = TestMarks::read(tasks_yml);
    let mut failed = String::new();
    for (name, output) in outputs {
        let entry = entries.iter().find(|entry| entry.name == *name);
        for problem in entry
            .map(|entry| entry_problems(entry, output, &marks))
            .unwrap_or_default()
        {
            failed.push_str(&format!("- {name}: {problem}\n"));
        }
    }
    failed
}

/// A saída não aprova a evidência, e por isso não pode ser reaproveitada.
pub(crate) fn refused(entry: &EvidenceEntry, output: &[u8], tasks_yml: &Path) -> bool {
    !entry_problems(entry, output, &TestMarks::read(tasks_yml)).is_empty()
}

fn entry_problems(entry: &EvidenceEntry, output: &[u8], marks: &TestMarks) -> Vec<String> {
    let Some(value) = entry.fields.get(TESTS_FIELD) else {
        return Vec::new();
    };
    result_problems(&cited(value), &String::from_utf8_lossy(output), marks)
}

/// Evidência que espera a conferência do usuário: a de um tipo com aval e sem `Testes`.
pub(crate) fn awaits_user(entry: &EvidenceEntry, kinds: &[String]) -> bool {
    kinds.contains(&entry.kind) && !entry.fields.contains_key(TESTS_FIELD)
}

/// A evidência `name` do texto de "Evidências" é decidida pelos testes.
pub(crate) fn has_tests(text: &str, name: &str) -> bool {
    !tests_values(&evidence_lines(text, name)).is_empty()
}

fn tests_values<'t>(lines: &[&'t str]) -> Vec<&'t str> {
    lines
        .iter()
        .filter_map(|line| evidence_subitem(line))
        .filter(|(field, _)| *field == TESTS_FIELD)
        .map(|(_, value)| value)
        .collect()
}

/// Problemas dos subitens das evidências, com os campos do formato da tarefa em `content`.
pub(crate) fn subitem_errors(
    harness: &Harness,
    content: &str,
    section: &str,
    require: bool,
) -> Result<Vec<String>> {
    let tasks_yml = harness.config_file("tasks.yml");
    let execution = config_get(&tasks_yml, "execution_section")?;
    let text = markdown_subsection(content, &execution, section).unwrap_or_default();
    let mut fields = fields_of(&tasks_yml);
    if let Some(fields) = &mut fields {
        accept_oracle(fields);
    }
    let kinds = EvidenceKinds::read(|key| config_get(&tasks_yml, key).ok());
    let scope = if definition::is_marked(content) {
        Scope::All
    } else {
        Scope::Declared
    };
    let mut declared = definition::errors(&text, section, &kinds, scope);
    declared.extend(manual_case::kind_errors(&text, section, &kinds.manual));
    if !content_is_lean(content)? {
        if let Some(fields) = &mut fields {
            fields.optional.retain(|field| field != TESTS_FIELD);
        }
        let mut errors = evidence_fields::subitem_errors(&text, section, fields.as_ref(), require);
        errors.extend(declared);
        return Ok(errors);
    }
    let check = Check { section, require };
    Ok(blocks_of(&text)
        .iter()
        .flat_map(|block| block_errors(block, &kinds, fields.as_ref(), &check))
        .chain(declared)
        .collect())
}

/// O projeto já instalado não tem o `Oráculo` na configuração dos subitens.
fn accept_oracle(fields: &mut EvidenceFields) {
    let oracle = definition::ORACLE_FIELD;
    if !fields.optional.iter().any(|field| field == oracle) {
        fields.optional.push(oracle.to_string());
    }
}

/// Uma evidência por bloco: a linha sem recuo e as recuadas abaixo dela.
pub(crate) fn blocks_of(text: &str) -> Vec<Vec<&str>> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match blocks.last_mut() {
            Some(block) if is_indented(line) => block.push(line),
            _ => blocks.push(vec![line]),
        }
    }
    blocks
}

fn block_errors(
    block: &[&str],
    kinds: &EvidenceKinds,
    fields: Option<&EvidenceFields>,
    check: &Check,
) -> Vec<String> {
    let text = block.join("\n");
    let automatic = parse_evidence_entries(&text, &kinds.from_verify)
        .first()
        .is_some_and(|entry| entry.kind == kinds.automatic || entry.kind == kinds.from_verify);
    let values = tests_values(block);
    let mut errors: Vec<String> = tests_problems(&values, automatic)
        .into_iter()
        .map(|problem| {
            format!(
                "'{}' com '{TESTS_FIELD}' {problem}: {}",
                check.section, block[0]
            )
        })
        .collect();
    let fields = fields.map(|fields| lean_fields(fields, automatic, !values.is_empty()));
    errors.extend(evidence_fields::subitem_errors(
        &text,
        check.section,
        fields.as_ref(),
        check.require,
    ));
    errors
}

fn tests_problems(values: &[&str], automatic: bool) -> Vec<&'static str> {
    let mut problems = Vec::new();
    if values.iter().any(|value| !is_name_list(value)) {
        problems.push("fora do formato (use os nomes entre crases, separados por vírgula)");
    }
    if values.len() > 1 {
        problems.push("repetido na mesma evidência");
    }
    if !values.is_empty() && !automatic {
        problems.push("em evidência que não é automática");
    }
    problems
}

/// Campos de uma evidência no formato novo: a automática exige menos, e o resto vira opcional.
fn lean_fields(fields: &EvidenceFields, automatic: bool, has_tests: bool) -> EvidenceFields {
    let names = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect();
    let required: Vec<String> = match (automatic, has_tests) {
        (true, true) => names(&[TITLE_FIELD, PROOF_FIELD, COVERS_FIELD]),
        (true, false) => names(&[TITLE_FIELD, PROOF_FIELD, SNIPPET_FIELD, COVERS_FIELD]),
        (false, _) => fields.required.clone(),
    };
    let mut optional: Vec<String> = Vec::new();
    let tests = TESTS_FIELD.to_string();
    for field in fields
        .required
        .iter()
        .chain(&fields.optional)
        .chain([&tests])
    {
        if !required.contains(field) && !optional.contains(field) {
            optional.push(field.clone());
        }
    }
    EvidenceFields { required, optional }
}
