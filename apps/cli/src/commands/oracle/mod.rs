//! Oráculo das evidências: a máquina decide se cada uma comprova a tarefa (SPEC-110).

pub(crate) mod approved;
pub mod command;
pub(crate) mod definition;
pub(crate) mod gate;
pub(crate) mod reopen;
pub(crate) mod reopen_avals;
pub(crate) mod reopen_notice;
pub(crate) mod review;
pub(crate) mod standing;
pub(crate) mod structure;
pub(crate) mod text;
pub(crate) mod verdict;
pub(crate) mod warnings;
pub(crate) mod watch_list;

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};

use self::definition::{Class, Oracle};
use self::verdict::{Item, Judged, Ruling, Status, Verdict};
use super::evidence_tests::{self, TESTS_FIELD};
use super::task::{EvidenceEntry, EvidenceKinds, TaskDoc, Tasks};
use super::test_results::{read_results, Outcome, TestMarks};
use crate::support::sha256_hex;

const MARK_KEY: &str = "oracle";
const MARK_VALUE: &str = "1";
const SUCCESS_LINE: &str = "# código de saída: 0";

/// O que a conferência de todas as evidências de uma tarefa tem em comum.
pub(crate) struct Base<'a> {
    /// Pasta das evidências.
    pub(super) dir: &'a Path,
    /// IDs como o comando os recebe, para as mensagens.
    pub(super) task: &'a str,
    pub(super) kinds: &'a EvidenceKinds,
    pub(super) marks: &'a TestMarks,
}

/// Bytes do arquivo da evidência e do acompanhante dele.
struct Files {
    content: Option<Vec<u8>>,
    companion: Option<Vec<u8>>,
}

/// Veredicto de uma evidência pelos arquivos gravados; não grava nada.
pub(crate) fn evaluate(base: &Base, id: &str, entry: &EvidenceEntry) -> Result<Verdict> {
    let class = definition::class_of(entry, base.kinds);
    let content = read_optional(&base.dir.join(&entry.name))?;
    let companion = match class {
        Class::Image => read_optional(&definition::companion_of(base.dir, &entry.name))?,
        _ => None,
    };
    let files = Files { content, companion };
    let declared = definition::oracle_of(entry, class, files.companion.is_some());
    let oracle = match &declared {
        Ok(oracle) => *oracle,
        Err(_) => definition::default_of(class, files.companion.is_some()),
    };
    let ruling = Ruling { class, oracle };
    let judged = match (&files.content, &declared) {
        (None, _) if class != Class::Manual => missing_file(base.task),
        (_, Err(accepted)) => Judged::refused(format!(
            "Oráculo fora do formato (use: {accepted}). {NOT_PROVEN}"
        )),
        (_, Ok(_)) => judge(base, entry, ruling, &files)?,
    };
    Ok(Verdict::new(id, entry, ruling, judged)
        .with_hashes(files.content.as_deref(), files.companion.as_deref()))
}

/// Veredicto de uma evidência solta, para quem não mostra a mensagem com os IDs da tarefa.
fn verdict_of(tasks: &Tasks, dir: &Path, id: &str, entry: &EvidenceEntry) -> Result<Verdict> {
    let base = Base {
        dir,
        task: "",
        kinds: &tasks.evidence_kinds(),
        marks: &TestMarks::read(&tasks.harness.config_file("tasks.yml")),
    };
    evaluate(&base, id, entry)
}

/// Se a máquina reprova a evidência pelas regras declaradas nela. Sem veredicto na tarefa ou sem regra
/// na evidência, não há o que reprovar: o oráculo padrão daria todo texto livre como reprovado.
pub(crate) fn fails(tasks: &Tasks, folder: &Path, id: &str, entry: &EvidenceEntry) -> Result<bool> {
    let rules = [TESTS_FIELD, text::TRECHO, text::FALHA];
    let is_ruled = rules.iter().any(|field| entry.fields.contains_key(*field));
    if !is_ruled || !standing::is_marked(folder) {
        return Ok(false);
    }
    let verdict = verdict_of(tasks, &tasks.evidence_dir(folder)?, id, entry)?;
    Ok(verdict.resultado == Status::Reprovou)
}

const NOT_PROVEN: &str = "A evidência não comprova a tarefa.";

fn judge(base: &Base, entry: &EvidenceEntry, ruling: Ruling, files: &Files) -> Result<Judged> {
    let text = String::from_utf8_lossy(files.content.as_deref().unwrap_or_default());
    Ok(match ruling.oracle {
        Oracle::Testes => judge_tests(base.marks, entry, &text),
        Oracle::Texto => judge_text(base.kinds, entry, &text),
        Oracle::Estrutura => structure::judge(base.dir, entry, files.companion.as_deref())?,
        Oracle::Humano => judge_human(entry, ruling.class),
    })
}

fn missing_file(task: &str) -> Judged {
    Judged::refused(format!(
        "arquivo não gerado; rode vostok task evidence {task} --antecipada. {NOT_PROVEN}"
    ))
}

fn judge_text(kinds: &EvidenceKinds, entry: &EvidenceEntry, log: &str) -> Judged {
    let searched = if entry.kind == kinds.diff {
        text::added_lines(log)
    } else {
        text::without_header(log)
    };
    judge_search(entry, &searched)
}

/// Busca do `Trecho` e da `Falha`, comum ao log, ao diff e ao acompanhante do print.
fn judge_search(entry: &EvidenceEntry, searched: &str) -> Judged {
    let field = |name: &str| entry.fields.get(name).map_or("", String::as_str);
    let items = text::items(searched, field(text::TRECHO), field(text::FALHA));
    let mut problems: Vec<String> = items.iter().filter_map(text::problem).collect();
    if !items.iter().any(|item| item.campo == text::TRECHO) {
        problems.push("o Trecho não tem texto que dê para buscar (cite entre crases).".into());
    }
    Judged::decided(items, proven(problems))
}

fn judge_tests(marks: &TestMarks, entry: &EvidenceEntry, log: &str) -> Judged {
    let cited = evidence_tests::cited(entry.fields.get(TESTS_FIELD).map_or("", String::as_str));
    let mut problems = Vec::new();
    if !text::header(log).any(|line| line == SUCCESS_LINE) {
        problems.push("o comando não terminou com código de saída 0.".to_string());
    }
    if cited.is_empty() {
        problems.push("o subitem Testes não cita nenhum teste entre crases.".to_string());
    }
    let failed = evidence_tests::result_problems(&cited, log, marks);
    problems.extend(failed.into_iter().map(|problem| format!("{problem}.")));
    let results = read_results(log, marks);
    let items = evidence_tests::cited_results(&cited, &results)
        .into_iter()
        .map(|(name, outcome)| Item {
            campo: TESTS_FIELD,
            texto: name.clone(),
            passou: outcome == Some(Outcome::Passed),
            linha: None,
        })
        .collect();
    Judged::decided(items, proven(problems))
}

fn proven(problems: Vec<String>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("{problem} {NOT_PROVEN}"))
        .collect()
}

fn judge_human(entry: &EvidenceEntry, class: Class) -> Judged {
    let declared = entry.fields.contains_key(definition::ORACLE_FIELD);
    let subject = match class {
        Class::Video => "vídeo",
        Class::Manual => "evidência manual",
        Class::Image if !declared => return print_without_companion(&entry.name),
        _ => "evidência com Oráculo: humano",
    };
    Judged::human(format!(
        "a máquina não confere {subject}; a conferência é do usuário. Nada foi registrado."
    ))
}

fn print_without_companion(name: &str) -> Judged {
    Judged::human(format!(
        "print sem acompanhante; a conferência é do usuário. Para a máquina conferir, o comando grava $VOSTOK_EVIDENCE/{} com `arvore` e `texto`.",
        definition::companion_name(name)
    ))
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => {
            Err(error).with_context(|| format!("não foi possível ler {}", path.display()))
        }
    }
}

pub(super) fn hash_of(content: Option<&[u8]>) -> Option<String> {
    content.map(sha256_hex)
}

/// Marca a tarefa em pasta para seguir as recusas do oráculo; o arquivo único fica sem ela.
pub(crate) fn mark(folder: &Path) -> Result<()> {
    let doc = TaskDoc::at(folder);
    if !doc.folder() {
        return Ok(());
    }
    doc.put(MARK_KEY, MARK_VALUE)
}

/// Hashes e marca da tarefa que acabou de ser criada.
pub(crate) fn store_new_task(folder: &Path, content_hash_field: &str) -> Result<()> {
    TaskDoc::at(folder).store_hashes(content_hash_field)?;
    mark(folder)
}
