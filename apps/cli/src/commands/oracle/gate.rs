//! Recusa e aviso do oráculo na geração antecipada, na finalização e no `finish` (SPEC-110).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::command::verdicts;
use super::definition::{self, Oracle};
use super::verdict::{Status, Verdict, FOLDER};
use super::{approved, review, standing, verdict_of};
use crate::commands::quick::task_ref;
use crate::commands::task::{evidence_id, id_list, utc_now, EvidenceEntry, TaskDoc, Tasks};
use crate::evidence_reuse::command_hash;
use crate::support::sha256_hex;

const COUNTED_FIELD: &str = "oracle_counted";
const STEP_AHEAD: &str = "evidências antecipadas";
const STEP_FINISHING: &str = "evidências";
/// Nome próprio para o `task advance` não pedir conferência no lugar do ajuste.
const CHANGED_DEFINITION: &str = "definição dos oráculos";

/// O que as três entradas do portão leem da tarefa.
struct Checked {
    file: PathBuf,
    dir: PathBuf,
    marked: bool,
    entries: Vec<EvidenceEntry>,
    verdicts: Vec<Verdict>,
}

impl Checked {
    fn load(tasks: &Tasks, spec: &str, task: &str) -> Result<Checked> {
        let file = tasks.find_task(spec, task)?;
        let content = TaskDoc::at(&file).text()?;
        Ok(Checked {
            dir: tasks.evidence_dir(&file)?,
            marked: definition::is_marked(&content),
            entries: tasks.evidence_entries(&content)?,
            verdicts: verdicts(tasks, spec, task, &[])?,
            file,
        })
    }

    fn refused(&self) -> impl Iterator<Item = &Verdict> {
        self.verdicts
            .iter()
            .filter(|verdict| verdict.resultado == Status::Reprovou)
    }

    /// Só a tarefa marcada grava; o veredicto de evidência que saiu da lista não fica para trás.
    fn store(&mut self) -> Result<()> {
        clear(&self.dir.join(FOLDER))?;
        for verdict in &mut self.verdicts {
            verdict.store(&self.dir, utc_now())?;
        }
        Ok(())
    }

    /// Grava os veredictos e, sem nenhuma reprovada, as aprovações da máquina; `false` com reprovada.
    fn approve(&mut self, tasks: &Tasks) -> Result<bool> {
        standing::retire(tasks, &self.file, None)?;
        self.store()?;
        if self.refused().next().is_some() {
            return Ok(false);
        }
        review::record(tasks, &self.file, &self.verdicts)?;
        Ok(true)
    }

    /// A tarefa sem a marca só avisa; `cited` são as linhas da busca antiga, para não repetir.
    fn warn(&self, cited: &[String]) {
        let searched = self
            .refused()
            .filter(|verdict| matches!(verdict.oraculo, Oracle::Texto | Oracle::Estrutura));
        for verdict in searched {
            let mention = format!("de {} ", verdict.evidencia);
            if cited.iter().any(|line| line.contains(&mention)) {
                continue;
            }
            for problem in &verdict.problems {
                println!(
                    "Aviso: {} {}: {problem}",
                    verdict.evidencia, verdict.arquivo
                );
            }
        }
    }

    fn problem_lines(&self) -> String {
        self.refused()
            .flat_map(|verdict| {
                verdict.problems.iter().map(move |problem| {
                    format!("\n- {} {}: {problem}", verdict.evidencia, verdict.arquivo)
                })
            })
            .collect()
    }

    fn refused_ids(&self) -> String {
        let ids: Vec<&str> = self
            .refused()
            .map(|verdict| verdict.evidencia.as_str())
            .collect();
        ids.join(", ")
    }

    /// Sem isto, a saída recusada voltaria do índice na próxima geração.
    fn forget_outputs(&self, tasks: &Tasks) {
        let index = tasks.reuse_index();
        for verdict in self.refused() {
            let command = self
                .entries
                .iter()
                .find(|entry| entry.name == verdict.arquivo)
                .map_or("", |entry| entry.rest.trim_matches('`'));
            if command.is_empty() {
                continue;
            }
            if let Err(error) = index.forget(&command_hash(command)) {
                eprintln!(
                    "Aviso: a saída recusada continua no índice de reaproveitamento: {error}"
                );
            }
        }
    }

    /// Chave de cada reprovada: o conteúdo sem data nem tempos, com o que a evidência declara.
    fn content_keys(&self, tasks: &Tasks) -> Result<Vec<String>> {
        self.refused()
            .map(|verdict| {
                let path = self.dir.join(&verdict.arquivo);
                let content = if path.is_file() {
                    tasks.review_hashes(&fs::read(&path)?).current
                } else {
                    String::new()
                };
                let companion = verdict.acompanhante.as_deref().unwrap_or_default();
                let key = format!("{content}{}{companion}", verdict.definition());
                Ok(sha256_hex(key.as_bytes()))
            })
            .collect()
    }
}

fn clear(folder: &Path) -> Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with("EV-") && name.ends_with(".json") {
            fs::remove_file(&path)
                .with_context(|| format!("não foi possível apagar {}", path.display()))?;
        }
    }
    Ok(())
}

/// Grava os veredictos e recusa a tarefa marcada; na outra, só avisa.
pub(crate) fn ahead(tasks: &Tasks, spec: &str, task: &str, warned: &[String]) -> Result<()> {
    let mut checked = Checked::load(tasks, spec, task)?;
    if !checked.marked {
        checked.warn(warned);
        return Ok(());
    }
    if checked.approve(tasks)? {
        return Ok(());
    }
    refuse_ahead(tasks, spec, task, &checked)
}

/// Como `ahead`, mas a recusa conta tentativa.
pub(crate) fn finishing(tasks: &Tasks, spec: &str, task: &str) -> Result<()> {
    let mut checked = Checked::load(tasks, spec, task)?;
    if !checked.marked {
        checked.warn(&[]);
        return Ok(());
    }
    if checked.approve(tasks)? {
        return Ok(());
    }
    refuse_finishing(tasks, task, &checked)
}

/// A retomada e o ajuste recomeçam a contagem: a mesma saída volta a valer uma tentativa.
pub(crate) fn reset_attempts(file: &Path) -> Result<()> {
    let doc = TaskDoc::at(file);
    doc.set("attempts", "0")?;
    if id_list(file, COUNTED_FIELD).is_empty() {
        return Ok(());
    }
    doc.put(COUNTED_FIELD, "[]")
}

/// A conferência aceita pela pessoa não segura a evidência que o oráculo reprova.
pub(crate) fn refuses(tasks: &Tasks, file: &Path, content: &str, name: &str) -> Result<bool> {
    let dir = tasks.evidence_dir(file)?;
    if !definition::is_marked(content) || !dir.join(name).is_file() {
        return Ok(false);
    }
    let entries = tasks.evidence_entries(content)?;
    let Some((index, entry)) = entries.iter().enumerate().find(|(_, e)| e.name == name) else {
        return Ok(false);
    };
    let verdict = verdict_of(tasks, &dir, &evidence_id(index), entry)?;
    Ok(verdict.resultado == Status::Reprovou)
}

/// Compara de novo, sem ler o veredicto gravado: o de uma definição antiga não vale.
pub(crate) fn finish_problems(
    tasks: &Tasks,
    spec: &str,
    task: &str,
) -> Result<Vec<(&'static str, String, String)>> {
    let ids = task_ref::joined(spec, task, " ");
    let file = tasks.find_task(spec, task)?;
    if let Some(refusal) = approved::check(tasks, &file)? {
        let next = format!("vostok task adjust record {ids} \"<resumo>\"");
        return Ok(vec![(CHANGED_DEFINITION, refusal, next)]);
    }
    let checked = Checked::load(tasks, spec, task)?;
    if !checked.marked {
        return Ok(Vec::new());
    }
    let next = format!("vostok task check {ids}");
    let mut problems = Vec::new();
    for verdict in checked.refused() {
        for problem in &verdict.problems {
            let detail = format!("{} {}: {problem}", verdict.evidencia, verdict.arquivo);
            problems.push((STEP_FINISHING, detail, next.clone()));
        }
    }
    for (detail, next) in review::finish_problems(tasks, &checked.file, &ids)? {
        problems.push((STEP_FINISHING, detail, next));
    }
    Ok(problems)
}

/// Nem resultado nem tentativa mudam: a antecipada é o rascunho do agente (RN-09).
fn refuse_ahead(tasks: &Tasks, spec: &str, task: &str, checked: &Checked) -> Result<()> {
    checked.forget_outputs(tasks);
    tasks.record_step(
        &checked.file,
        STEP_AHEAD,
        "reprovadas",
        &checked.refused_ids(),
    )?;
    let doc = TaskDoc::at(&checked.file);
    let status = doc.get("status")?;
    if status == tasks.status.awaiting_review || status == tasks.status.executed {
        doc.set("status", &tasks.status.in_progress)?;
    }
    bail!(
        "evidências antecipadas de {task} reprovadas pelo oráculo; corrija e execute vostok task evidence {} --antecipada:{}",
        task_ref::joined(spec, task, " "),
        checked.problem_lines()
    )
}

fn refuse_finishing(tasks: &Tasks, task: &str, checked: &Checked) -> Result<()> {
    checked.forget_outputs(tasks);
    let doc = TaskDoc::at(&checked.file);
    doc.set("evidence_result", "failed")?;
    let attempts = count_attempt(tasks, checked)?;
    let max_attempts: u64 = tasks.cfg("max_attempts")?.parse().unwrap_or(0);
    let blocked = attempts >= max_attempts;
    let status = if blocked {
        &tasks.status.blocked
    } else {
        &tasks.status.in_progress
    };
    doc.set("status", status)?;
    let detail = format!("tentativa {attempts} de {max_attempts}");
    tasks.record_step(&checked.file, STEP_FINISHING, "failed", &detail)?;
    let problems = checked.problem_lines();
    if blocked {
        bail!("a tarefa {task} ficou bloqueada depois de {attempts} tentativas. PARE: responda com o template `blocker`, mostrando as falhas, e aguarde a decisão do usuário:{problems}");
    }
    bail!(
        "evidências de {task} reprovadas pelo oráculo; corrija e execute vostok task evidence de novo:{problems}"
    )
}

/// Uma tentativa por conteúdo: a rodada só conta se trouxer reprovação ainda não contada (RN-09).
fn count_attempt(tasks: &Tasks, checked: &Checked) -> Result<u64> {
    let doc = TaskDoc::at(&checked.file);
    let attempts: u64 = doc.get("attempts")?.parse().unwrap_or(0);
    let mut counted = id_list(&checked.file, COUNTED_FIELD);
    let new: Vec<String> = checked
        .content_keys(tasks)?
        .into_iter()
        .filter(|key| !counted.contains(key))
        .collect();
    if new.is_empty() {
        return Ok(attempts);
    }
    counted.extend(new);
    doc.put(COUNTED_FIELD, &format!("[{}]", counted.join(", ")))?;
    doc.set("attempts", &(attempts + 1).to_string())?;
    Ok(attempts + 1)
}
