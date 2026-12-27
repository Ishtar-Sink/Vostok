//! Ideias de tarefa que não impedem a entrega, guardadas para o fim da spec, e o freio de tarefas
//! novas do `vostok plan extend` (SPEC-130).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Args, Subcommand};

use super::cycle::advance::pedido_of_process;
use super::finalize_checks::criterion_ids;
use super::plan::{bracket_ids, field, ExistingTask, Workspace};
use super::quick::task_ref::{is_quick_id, is_spec_id};
use super::task::{escape_pipes, status_of, task_entries, utc_now, Tasks};
use crate::support::markdown_table_rows;

pub(crate) const LIST_FILE: &str = "depois.md";
const NOT_SHOWN: &str = "-";
const DATE_LENGTH: usize = 10;
const HEADER: &str = "| # | Data | Título | Motivo | Mostrada |\n|---|---|---|---|---|\n";

#[derive(Debug, Subcommand)]
pub enum LaterCommand {
    /// Guarda uma ideia que não impede a entrega.
    Add {
        #[arg(value_name = "SPEC|QT")]
        owner: String,
        #[arg(value_name = "TÍTULO")]
        title: String,
        /// Por que a ideia não impede a entrega.
        #[arg(long, value_name = "MOTIVO", allow_hyphen_values = true)]
        motivo: String,
    },
    /// Lista as ideias guardadas.
    List {
        #[arg(value_name = "SPEC|QT")]
        owner: String,
    },
}

/// Motivo de uma tarefa nova quando nenhum ID da spec está sem tarefa.
#[derive(Debug, Default, Args)]
pub struct ExtendReason {
    /// Critérios ou requisitos da spec que não fecham sem a tarefa nova.
    #[arg(long, value_name = "CA-NN,RF-NN", value_delimiter = ',')]
    delivery: Vec<String>,
}

struct Idea {
    date: String,
    title: String,
    reason: String,
    shown: String,
}

impl Idea {
    fn line(&self, number: usize) -> String {
        format!("{number}. {}: {}", self.title, self.reason)
    }

    fn row(&self, number: usize) -> String {
        format!(
            "| {number} | {} | {} | {} | {} |\n",
            self.date,
            escape_pipes(&self.title),
            escape_pipes(&self.reason),
            self.shown
        )
    }
}

/// Células de uma linha da tabela, com o `\|` gravado de volta a `|`.
fn cells(row: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut chars = row.chars().peekable();
    while let Some(current) = chars.next() {
        match current {
            '|' => found.push(String::new()),
            '\\' if chars.next_if_eq(&'|').is_some() => push(&mut found, '|'),
            other => push(&mut found, other),
        }
    }
    found.iter().map(|cell| cell.trim().to_string()).collect()
}

fn push(cells: &mut [String], character: char) {
    if let Some(last) = cells.last_mut() {
        last.push(character);
    }
}

fn load(path: &Path) -> Result<Vec<Idea>> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    markdown_table_rows(&text)
        .iter()
        .map(|row| match cells(row).as_slice() {
            [_, _, date, title, reason, shown, _] => Ok(Idea {
                date: date.clone(),
                title: title.clone(),
                reason: reason.clone(),
                shown: shown.clone(),
            }),
            _ => bail!(
                "linha fora do formato em {}: {row}; deixe as cinco colunas # | Data | Título | Motivo | Mostrada",
                path.display()
            ),
        })
        .collect()
}

fn save(path: &Path, owner: &str, ideas: &[Idea]) -> Result<()> {
    let rows: String = ideas
        .iter()
        .enumerate()
        .map(|(index, idea)| idea.row(index + 1))
        .collect();
    fs::write(path, format!("# Para depois: {owner}\n\n{HEADER}{rows}"))
        .with_context(|| format!("não foi possível gravar {}", path.display()))
}

/// Arquivos de tarefa de uma pasta, sem a lista de ideias, que fica junto deles.
pub(crate) fn without_list(files: Vec<PathBuf>) -> Vec<PathBuf> {
    files
        .into_iter()
        .filter(|path| !path.ends_with(LIST_FILE))
        .collect()
}

fn list_path(tasks: &Tasks, owner: &str) -> Result<PathBuf> {
    if !is_spec_id(owner) && !is_quick_id(owner) {
        bail!("ID inválido: '{owner}'; use SPEC-NNN ou QT-NNN; nada foi gravado");
    }
    let folder = tasks.tasks_root.join(owner);
    if !folder.is_dir() {
        bail!("{owner} não tem pasta de tarefas; nada foi gravado");
    }
    Ok(folder.join(LIST_FILE))
}

fn one_line<'a>(text: &'a str, name: &str) -> Result<&'a str> {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) {
        bail!("{name} precisa de um texto numa linha só; nada foi gravado");
    }
    Ok(text)
}

fn add(tasks: &Tasks, owner: &str, title: &str, reason: &str) -> Result<()> {
    let path = list_path(tasks, owner)?;
    let title = one_line(title, "o título")?;
    let reason = one_line(reason, "--motivo")?;
    let mut ideas = load(&path)?;
    ideas.push(Idea {
        date: today(),
        title: title.to_string(),
        reason: reason.to_string(),
        shown: NOT_SHOWN.to_string(),
    });
    save(&path, owner, &ideas)?;
    println!("Ideia {} guardada em {}", ideas.len(), path.display());
    Ok(())
}

fn list(tasks: &Tasks, owner: &str) -> Result<()> {
    let ideas = load(&list_path(tasks, owner)?)?;
    if ideas.is_empty() {
        println!("Nenhuma ideia guardada em {owner}.");
    }
    for (index, idea) in ideas.iter().enumerate() {
        println!("{}", idea.line(index + 1));
    }
    Ok(())
}

pub(crate) fn run(tasks: &Tasks, command: LaterCommand) -> Result<()> {
    match command {
        LaterCommand::Add {
            owner,
            title,
            motivo,
        } => add(tasks, &owner, &title, &motivo),
        LaterCommand::List { owner } => list(tasks, &owner),
    }
}

fn today() -> String {
    utc_now().chars().take(DATE_LENGTH).collect()
}

/// Mostra as ideias pendentes depois da última tarefa. A tarefa já está concluída, então uma falha
/// aqui só avisa.
pub(crate) fn show_at_end(tasks: &Tasks, owner: &str) {
    if let Err(error) = show_pending(tasks, owner) {
        eprintln!("Aviso: a lista de ideias de {owner} não foi mostrada: {error:#}");
    }
}

fn show_pending(tasks: &Tasks, owner: &str) -> Result<()> {
    let path = list_path(tasks, owner)?;
    let mut ideas = load(&path)?;
    if ideas.iter().all(|idea| idea.shown != NOT_SHOWN) || !all_closed(tasks, owner)? {
        return Ok(());
    }
    println!("\n## Para depois\n\nEscolha o que vira trabalho; o resto fica guardado.\n");
    for (index, idea) in ideas.iter_mut().enumerate() {
        if idea.shown == NOT_SHOWN {
            println!("{}", idea.line(index + 1));
            idea.shown = today();
        }
    }
    save(&path, owner, &ideas)
}

fn all_closed(tasks: &Tasks, owner: &str) -> Result<bool> {
    if is_quick_id(owner) {
        return Ok(true);
    }
    Ok(task_entries(&tasks.tasks_root.join(owner))?
        .iter()
        .all(|task| tasks.status.closed(&status_of(task))))
}

impl Workspace {
    pub(crate) fn ids_to_cover(&self, spec: &Path, tasks: &[ExistingTask]) -> Result<Vec<String>> {
        let covered: HashSet<&str> = tasks
            .iter()
            .flat_map(|task| task.covers.iter().map(|id| id.trim()))
            .collect();
        let extend_ids: Vec<String> = bracket_ids(&field(spec, "extend_ids"))
            .into_iter()
            .map(|id| id.trim().to_string())
            .collect();
        let mut seen = HashSet::new();
        Ok(self
            .spec_ids(spec)?
            .into_iter()
            .filter(|id| !covered.contains(id.as_str()) || extend_ids.contains(id))
            .filter(|id| seen.insert(id.clone()))
            .collect())
    }

    /// IDs que o plano de extensão precisa cobrir; recusa a tarefa nova sem motivo (RF-30).
    pub(crate) fn extension_ids(
        &self,
        spec: &Path,
        existing: &[ExistingTask],
        reason: &ExtendReason,
    ) -> Result<Vec<String>> {
        let delivered = self.delivery_ids(spec, reason)?;
        let mut ids = self.ids_to_cover(spec, existing)?;
        for id in &delivered {
            if id.starts_with("RF-") && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        if !ids.is_empty() || !delivered.is_empty() || pedido_of_process().is_some() {
            return Ok(ids);
        }
        let spec_id = field(spec, "id");
        let nothing = "nenhum ID da spec está sem tarefa";
        if self.has_started_task(&spec_id)? {
            bail!("{nothing}. A {spec_id} já tem tarefa iniciada. Se um critério não fecha sem a tarefa nova, explique ao usuário e use --delivery <IDs>. Senão, guarde com: vostok task later add {spec_id} \"<título>\" --motivo \"<motivo>\"");
        }
        bail!("{nothing}; a spec {spec_id} não precisa de plano de extensão")
    }

    fn delivery_ids(&self, spec: &Path, reason: &ExtendReason) -> Result<Vec<String>> {
        let text = fs::read_to_string(spec)
            .with_context(|| format!("não foi possível ler {}", spec.display()))?;
        let mut known = criterion_ids(&text);
        known.extend(
            self.spec_ids(spec)?
                .into_iter()
                .filter(|id| id.starts_with("RF-")),
        );
        let given: Vec<String> = reason
            .delivery
            .iter()
            .map(|id| id.trim().to_string())
            .collect();
        if let Some(wrong) = given.iter().find(|id| !known.contains(id)) {
            bail!("--delivery: {wrong} não é um critério (CA) nem um requisito (RF) da spec; nada foi criado");
        }
        Ok(given)
    }

    fn has_started_task(&self, spec_id: &str) -> Result<bool> {
        let dir = self.tasks_dir(spec_id)?;
        if !dir.is_dir() {
            return Ok(false);
        }
        let waiting = [
            self.task_setting("status.pending")?,
            self.task_setting("status.approved")?,
        ];
        Ok(task_entries(&dir)?
            .iter()
            .any(|task| !waiting.contains(&status_of(task))))
    }
}
