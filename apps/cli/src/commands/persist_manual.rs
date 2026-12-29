//! Casos manuais no `vostok task persist`: os arquivos copiados, o que o guia diz de cada caso e a
//! conferência do guia (SPEC-135, RF-19).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::manual_progress::{Listed, Stage, FOLDER};
use super::manual_record::{command, place, records, stage_path, CaseRecord};
use super::persist_copy::{Copies, PENDING_REVIEW};
use super::task::Tasks;

const RESULT_FILE: &str = "resultado.txt";
const REVIEW: &str = ". Revisão: ";
/// Quanto do SHA-256 o guia mostra.
const HASH_LENGTH: usize = 8;
const VARIABLE: &str = "#{";

pub(super) struct PersistedCases {
    records: Vec<CaseRecord>,
    command: String,
}

impl PersistedCases {
    pub(super) fn open(tasks: &Tasks, file: &Path) -> Result<Self> {
        Ok(Self {
            records: records(tasks, file)?,
            command: command(file),
        })
    }

    /// Casos que não valem como prova, um por linha.
    pub(super) fn problems(&self) -> Vec<String> {
        let line = |record: &CaseRecord| {
            let name = &record.view.name;
            if let Some(error) = record.unreadable() {
                return Some(format!("- {name}: {error}"));
            }
            let problem = record.problem()?;
            Some(format!(
                "- {name}: {problem}; peça o teste ao usuário: {}",
                self.command
            ))
        };
        self.records.iter().filter_map(line).collect()
    }

    fn find(&self, name: &str) -> Option<&CaseRecord> {
        self.records.iter().find(|record| record.view.name == name)
    }

    pub(super) fn holds(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// Arquivos a copiar: o resultado de cada caso e os anexos que estão no disco.
    pub(super) fn files(&self) -> Vec<String> {
        let mut files = Vec::new();
        for record in &self.records {
            let name = &record.view.name;
            files.push(result_place(name));
            let present = record.attachments().filter(|file| file.path.is_file());
            files.extend(present.map(|file| place(name, &file.attachment)));
        }
        files
    }

    /// Conteúdo de um arquivo a copiar; o resultado do caso é montado aqui, não lido do disco.
    pub(super) fn read(&self, source: &Path, name: &str) -> Result<Vec<u8>> {
        let mut records = self.records.iter();
        if let Some(record) = records.find(|record| result_place(&record.view.name) == name) {
            return Ok(record.text().into_bytes());
        }
        let path = source.join(name);
        fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))
    }

    /// O arquivo do destino foi criado por este comando para um caso da tarefa, mesmo que de um teste
    /// anterior, ou o do lugar antigo.
    pub(super) fn is_ours(&self, name: &str) -> bool {
        self.records.iter().any(|record| {
            if record.view.name == name {
                return true;
            }
            let folder = format!("{FOLDER}/{}/", record.view.name);
            name.strip_prefix(&folder).is_some_and(is_case_file)
        })
    }

    /// O anexo `name` já tem a revisão no guia novo.
    pub(super) fn is_reviewed(&self, name: &str, copies: &Copies) -> bool {
        self.records.iter().any(|record| {
            let case = &record.view.name;
            let mut attached = record.attachments();
            let found = attached.find(|file| place(case, &file.attachment) == name);
            found.is_some_and(|file| review_of(case, file, copies) != PENDING_REVIEW)
        })
    }

    /// Ajusta os campos da entrada do caso que o arquivo antigo preenchia.
    pub(super) fn fill(&self, name: &str, values: &mut HashMap<&str, String>) {
        let Some(record) = self.find(name) else {
            return;
        };
        if !record.has_old_file {
            let texts = [
                ("FILE", "sem arquivo próprio; veja Anexos"),
                ("REVISAO", "não se aplica; a de cada anexo está em Anexos"),
            ];
            values.extend(texts.map(|(field, text)| (field, text.to_string())));
        } else if !record.view.has_script {
            return;
        }
        let failure = match record.view.fails_if.as_str() {
            "" => "o caso não passou",
            text => text,
        };
        for (field, text) in [
            ("TRECHO_ESPERADO", "o resultado e as marcas do caso"),
            ("TRECHO", "veja Resultado"),
            ("FALHA", failure),
        ] {
            let value = values.entry(field).or_default();
            if value.is_empty() || value.starts_with(VARIABLE) {
                *value = text.to_string();
            }
        }
    }

    /// Linhas de resultado e de anexos, logo depois da entrada da evidência.
    pub(super) fn block(&self, name: &str, copies: &Copies) -> String {
        let Some(record) = self.find(name) else {
            return String::new();
        };
        let result = result_place(name);
        let link = if copies.is_copied(&result) {
            format!(" ([roteiro, marcas e rodadas](<{result}>))")
        } else {
            String::new()
        };
        let mut block = format!("{}{link}{}\n", result_start(record), copies.note(&result));
        let lines: Vec<String> = record
            .attachments()
            .map(|file| attachment_line(name, file, copies))
            .collect();
        if lines.is_empty() {
            block.push_str("- **Anexos:** nenhum.\n");
        } else {
            block.push_str(&format!("- **Anexos:**\n{}\n", lines.join("\n")));
        }
        block
    }

    /// Casos cujo teste atual não está em `guide`.
    pub(super) fn outdated(&self, guide: &str) -> Vec<String> {
        let is_outdated = |record: &&CaseRecord| {
            let name = &record.view.name;
            let entry = entry_lines(guide, name);
            let has = |start: &str| entry.iter().any(|line| line.starts_with(start));
            let listed = |file: &Listed| {
                has(&linked_start(name, file)) || has(&format!("  - {}", described(file)))
            };
            !has(&result_start(record)) || !record.attachments().all(listed)
        };
        let outdated = self.records.iter().filter(is_outdated);
        outdated.map(|record| record.view.name.clone()).collect()
    }
}

fn result_place(name: &str) -> String {
    format!("{FOLDER}/{name}/{RESULT_FILE}")
}

/// `resultado.txt`, ou um anexo numerado em `antes/` ou `depois/`.
fn is_case_file(relative: &str) -> bool {
    if relative == RESULT_FILE {
        return true;
    }
    let Some((folder, file)) = relative.split_once('/') else {
        return false;
    };
    let is_stage = [Stage::Before, Stage::After]
        .iter()
        .any(|stage| stage.folder() == folder);
    let number = file.split_once('-').map_or("", |(number, _)| number);
    is_stage && number.len() >= 2 && number.bytes().all(|byte| byte.is_ascii_digit())
}

fn result_start(record: &CaseRecord) -> String {
    format!("- **Resultado:** {}", record.outcome())
}

fn origin_and_hash(file: &Listed) -> String {
    let attachment = &file.attachment;
    let hash: String = attachment.sha256.chars().take(HASH_LENGTH).collect();
    format!("({}, SHA-256 `{hash}`)", attachment.origin.as_str())
}

/// `depois/01-a.png (usuario, SHA-256 `1a2b3c4d`)`.
fn described(file: &Listed) -> String {
    format!("{} {}", stage_path(&file.attachment), origin_and_hash(file))
}

/// Começo da linha do anexo copiado, que muda quando o arquivo é outro.
fn linked_start(case: &str, file: &Listed) -> String {
    format!(
        "  - [{}](<{}>) {}",
        stage_path(&file.attachment),
        place(case, &file.attachment),
        origin_and_hash(file)
    )
}

fn attachment_line(case: &str, file: &Listed, copies: &Copies) -> String {
    let name = place(case, &file.attachment);
    if !file.path.is_file() {
        return format!("  - {}: arquivo ausente.", described(file));
    }
    let start = if copies.is_copied(&name) {
        linked_start(case, file)
    } else {
        format!("  - {}", described(file))
    };
    let review = review_of(case, file, copies);
    format!("{start}{}{REVIEW}{review}", copies.note(&name))
}

/// Revisão do anexo; a do guia anterior só vale para o mesmo arquivo, com o mesmo conteúdo.
fn review_of(case: &str, file: &Listed, copies: &Copies) -> String {
    copies.review_or(&place(case, &file.attachment), || {
        let start = linked_start(case, file);
        let mut lines = copies.previous.lines();
        let line = lines.find_map(|line| line.strip_prefix(start.as_str()))?;
        let (_, review) = line.split_once(REVIEW)?;
        (!review.contains(VARIABLE)).then(|| review.to_string())
    })
}

/// Linhas da entrada `## <name>` do guia.
fn entry_lines<'g>(guide: &'g str, name: &str) -> Vec<&'g str> {
    let heading = format!("## {name}");
    let after = guide.lines().skip_while(|line| *line != heading).skip(1);
    after.take_while(|line| !line.starts_with("## ")).collect()
}
