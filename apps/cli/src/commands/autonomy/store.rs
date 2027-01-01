//! Onde fica cada aval, a leitura pelo alvo e a gravação atômica de vários arquivos.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use super::record::{parse_block, Record, Target, BLOCK_KEY};
use crate::commands::metrics::cursors::Lock;
use crate::commands::state_block::{
    indented_end, is_key_line, joined, replace_block, with_task_block,
};
use crate::commands::story::store as story_store;
use crate::commands::{project, task};
use crate::harness::Harness;
use crate::safe_write::{stage_suffixed, Staged};
use crate::support::frontmatter_lines;

const HISTORY_KEY: &str = "autonomy_history";
const TEMP_SUFFIX: &str = ".aval.tmp";
const LOCK_NAME: &str = "aval";
const LOCK_BUSY: &str = "outro comando grava um aval agora; nada foi gravado: rode de novo";

/// Uma gravação de aval: `Grant` é um aval novo, que manda o anterior da spec para o histórico;
/// `Replace` regrava o mesmo aval (a revogação, por exemplo).
pub enum Write {
    Grant(Record),
    Replace(Record),
}

impl Write {
    pub fn record(&self) -> &Record {
        match self {
            Write::Grant(record) | Write::Replace(record) => record,
        }
    }
}

/// Arquivo pronto para gravar, com o conteúdo lido para restaurar numa falha.
pub(crate) struct Pending {
    pub(crate) path: PathBuf,
    pub(crate) original: String,
    pub(crate) updated: String,
}

/// Arquivo da spec: o primeiro fora do arquivo morto; o arquivado só na leitura.
fn spec_file(harness: &Harness, id: &str, allow_archived: bool) -> Result<PathBuf> {
    let files = project::spec_files(harness, id)?;
    let archive = harness.path("archive").ok();
    let archived = |path: &PathBuf| archive.as_ref().is_some_and(|dir| path.starts_with(dir));
    if let Some(found) = files.iter().find(|path| !archived(path)) {
        return Ok(found.clone());
    }
    match files.into_iter().next() {
        Some(file) if allow_archived => Ok(file),
        Some(_) => bail!("a {id} está arquivada; o aval não é gravado em spec arquivada"),
        None => bail!("spec {id} não encontrada"),
    }
}

/// Arquivo onde fica o aval do item: o `estado.yml` do projeto, o front-matter da spec, o arquivo
/// da história e o estado da tarefa (o `estado.yml` da pasta ou o front-matter do arquivo único).
pub fn location(harness: &Harness, target: &Target) -> Result<PathBuf> {
    match target {
        Target::Project(id) => {
            let path = project::project_dir(harness, id).join(project::STATE_FILE);
            if !path.is_file() {
                bail!("projeto {id} não encontrado");
            }
            Ok(path)
        }
        Target::Spec(id) => spec_file(harness, id, false),
        Target::Story { spec, story } => story_location(harness, spec, story),
        Target::Task { spec, task } => task_location(harness, spec, task),
    }
}

fn story_location(harness: &Harness, spec: &str, story: &str) -> Result<PathBuf> {
    let path = story_store::path_of(&harness.path("tasks")?.join(spec), story);
    if !path.is_file() {
        bail!("história {spec}/{story} não encontrada");
    }
    Ok(path)
}

fn task_location(harness: &Harness, spec: &str, task_id: &str) -> Result<PathBuf> {
    task::init_layout(harness);
    let tasks = harness.path("tasks")?.join(spec);
    let folder =
        crate::commands::quick::task_ref::checked_folder(&harness.path("tasks")?, spec, task_id)?;
    if task::is_task_folder(&folder) {
        return Ok(folder.join(&task::layout().state));
    }
    let single = tasks.join(format!("{task_id}.md"));
    if single.is_file() {
        return Ok(single);
    }
    bail!("tarefa {spec}/{task_id} não encontrada")
}

/// Aval gravado no item; a spec arquivada também é lida.
pub fn load(harness: &Harness, target: &Target) -> Result<Option<Record>> {
    let path = match target {
        Target::Spec(id) => spec_file(harness, id, true)?,
        _ => location(harness, target)?,
    };
    let content = read(&path)?;
    let lines = if is_markdown(&path) {
        frontmatter_lines(&content)
            .ok_or_else(|| anyhow!("front-matter não encontrado em {}", path.display()))?
    } else {
        content.lines().collect()
    };
    parse_block(target, &lines).with_context(|| format!("aval ilegível em {}", path.display()))
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("não foi possível ler {}", path.display()))
}

fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "md")
}

/// Conteúdo novo do arquivo com o aval gravado; o resto do arquivo fica igual.
pub(crate) fn render(path: &Path, content: &str, write: &Write) -> Result<String> {
    if is_markdown(path) {
        return render_markdown(path, content, write);
    }
    if matches!(write.record().target, Target::Task { .. }) {
        let block = write.record().block_lines();
        return Ok(with_task_block(content, BLOCK_KEY, &block));
    }
    let mut lines: Vec<String> = content.lines().map(String::from).collect();
    apply(&mut lines, write);
    Ok(joined(&lines))
}

/// Troca só as linhas do front-matter, mantendo os delimitadores e o corpo byte a byte.
fn render_markdown(path: &Path, content: &str, write: &Write) -> Result<String> {
    let raw: Vec<&str> = content.split_inclusive('\n').collect();
    let is_delimiter = |line: &str| line.trim_end_matches(['\n', '\r']) == "---";
    let closing = match raw.first() {
        Some(first) if is_delimiter(first) => raw
            .iter()
            .skip(1)
            .position(|line| is_delimiter(line))
            .map(|index| index + 1),
        _ => None,
    };
    let Some(closing) = closing else {
        bail!("front-matter não encontrado em {}", path.display());
    };
    let mut lines: Vec<String> = raw[1..closing]
        .iter()
        .map(|line| line.trim_end_matches(['\n', '\r']).to_string())
        .collect();
    apply(&mut lines, write);
    let mut out = String::from(raw[0]);
    out.push_str(&joined(&lines));
    raw[closing..].iter().for_each(|line| out.push_str(line));
    Ok(out)
}

/// Grava o bloco; no aval novo de uma spec, o anterior legível vai antes para o histórico.
fn apply(lines: &mut Vec<String>, write: &Write) {
    let record = write.record();
    if let (Write::Grant(_), Target::Spec(_)) = (write, &record.target) {
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        if let Ok(Some(previous)) = parse_block(&record.target, &refs) {
            append_history(lines, &previous);
        }
    }
    replace_block(lines, BLOCK_KEY, &record.block_lines(), None);
}

/// Acrescenta o aval anterior a `autonomy_history`, criada antes do bloco `autonomy`.
fn append_history(lines: &mut Vec<String>, previous: &Record) {
    let item = previous.history_item();
    if let Some(start) = lines.iter().position(|line| is_key_line(line, HISTORY_KEY)) {
        let end = indented_end(lines, start);
        lines.insert(end, item);
        return;
    }
    let at = lines
        .iter()
        .position(|line| is_key_line(line, BLOCK_KEY))
        .unwrap_or(lines.len());
    lines.splice(at..at, [format!("{HISTORY_KEY}:"), item]);
}

/// Grava um aval só.
pub fn save(harness: &Harness, write: Write) -> Result<()> {
    save_all(harness, &[write])
}

/// Pasta do estado local de cada clone, fora do git.
pub(crate) fn state_dir(harness: &Harness) -> PathBuf {
    harness
        .path("state")
        .unwrap_or_else(|_| harness.root.join(".state"))
}

/// Trava do aval, solta quando o valor sai de escopo.
pub(crate) fn lock(harness: &Harness) -> Result<Lock> {
    Lock::acquire(&state_dir(harness).join("autonomy"), LOCK_NAME).map_err(|_| anyhow!(LOCK_BUSY))
}

/// Grava vários avais, tudo ou nada, sob a trava do aval: monta todos os arquivos, confere que
/// cada um pode ser gravado e só então grava.
pub fn save_all(harness: &Harness, writes: &[Write]) -> Result<()> {
    let _lock = lock(harness)?;
    let pending = prepare(harness, writes)?;
    for item in &pending {
        if let Err(error) = OpenOptions::new().append(true).open(&item.path) {
            bail!(
                "não foi possível gravar {}: {error}; nada foi gravado",
                item.path.display()
            );
        }
    }
    commit(&pending)
}

fn prepare(harness: &Harness, writes: &[Write]) -> Result<Vec<Pending>> {
    let mut pending: Vec<Pending> = Vec::new();
    for write in writes {
        let target = &write.record().target;
        let path = location(harness, target)?;
        if pending.iter().any(|item| item.path == path) {
            bail!(
                "o aval de {} aparece duas vezes na mesma gravação; nada foi gravado",
                target.id()
            );
        }
        let original = read(&path)?;
        let updated = render(&path, &original, write)?;
        pending.push(Pending {
            path,
            original,
            updated,
        });
    }
    Ok(pending)
}

/// Prepara todos os temporários; numa falha, os já prontos são apagados ao sair de escopo.
fn stage_all(pending: &[Pending]) -> Result<Vec<Staged>> {
    pending
        .iter()
        .map(|item| {
            stage_suffixed(&item.path, TEMP_SUFFIX, item.updated.as_bytes()).map_err(|error| {
                anyhow!(
                    "não foi possível gravar {}: {error}; nada foi gravado",
                    item.path.display()
                )
            })
        })
        .collect()
}

pub(crate) fn commit(pending: &[Pending]) -> Result<()> {
    commit_with(pending, |from, to| fs::rename(from, to))
}

/// Grava todos os temporários e só então renomeia; numa falha no meio, restaura os já
/// renomeados.
pub(super) fn commit_with(
    pending: &[Pending],
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<()> {
    let staged = stage_all(pending)?;
    for (index, (item, ready)) in pending.iter().zip(&staged).enumerate() {
        if let Err(error) = rename(&ready.temp, &ready.dest) {
            for done in &pending[..index] {
                // O erro a relatar é o da troca; a volta é melhor esforço.
                let _ = crate::safe_write::write(&done.path, &done.original);
            }
            bail!(
                "não foi possível gravar {}: {error}; os arquivos já gravados voltaram ao conteúdo anterior",
                item.path.display()
            );
        }
    }
    Ok(())
}
