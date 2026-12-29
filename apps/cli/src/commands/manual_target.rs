//! Caso manual que vai receber anexo, resultado de antes ou andamento: as conferências e as gravações
//! comuns à CLI e ao painel (SPEC-135, RF-05, RF-07, RF-10).

use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::Error;

use super::evidence_fields::evidence_lines;
use super::evidence_marks::MarkItems;
use super::manual_attachment::{self, Incoming};
use super::manual_case::mark_items;
use super::manual_progress::{Attachment, Before, Case, Origin, Stage};
use super::manual_report::decision_of;
use super::manual_rounds;
use super::task::{is_valid_evidence_name, status_of, task_id_of, EvidenceEntry, Tasks};

const NOTHING: &str = "; nada foi gravado";

/// Por que o caso não recebeu a gravação; o painel escolhe por ele o código da resposta.
#[derive(Debug)]
pub(crate) enum WriteError {
    NotFound(String),
    Conflict(String),
    /// Rótulo do caso que já tem decisão.
    Decided(String),
    Invalid(String),
    Other(Error),
}

impl fmt::Display for WriteError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(text) | Self::Conflict(text) | Self::Invalid(text) => {
                out.write_str(text)
            }
            Self::Decided(label) => write!(
                out,
                "{label} já tem resultado; retire-o antes de mudar o teste{NOTHING}"
            ),
            Self::Other(error) => write!(out, "{error:#}"),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<Error> for WriteError {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

/// Evidência manual que o usuário citou, com o texto da tarefa de onde ela saiu.
pub(crate) struct Cited {
    pub id: String,
    /// `EV-NN arquivo`, citado nas mensagens.
    pub label: String,
    pub entry: EvidenceEntry,
    pub content: String,
}

pub(crate) fn cited(tasks: &Tasks, file: &Path, given: &str) -> Result<Cited, WriteError> {
    let content = tasks.review_content(file)?;
    let (id, name) = tasks
        .resolve_evidence(&content, &task_id_of(file), given)
        .map_err(|error| WriteError::NotFound(format!("{error:#}")))?;
    let label = format!("{id} {name}");
    let manual = tasks.manual_kind();
    let mut entries = tasks.evidence_entries(&content)?.into_iter();
    let Some(entry) = entries.find(|entry| entry.name == name && entry.kind == manual) else {
        return Err(WriteError::Conflict(format!(
            "{label} não é um caso de teste manual{NOTHING}"
        )));
    };
    Ok(Cited {
        id,
        label,
        entry,
        content,
    })
}

pub(crate) fn require_open(tasks: &Tasks, file: &Path) -> Result<(), WriteError> {
    let status = status_of(file);
    if tasks.status.closed(&status) {
        return Err(WriteError::Conflict(format!(
            "a tarefa {} está com status '{status}'; o caso não recebe mais anexo nem resultado de antes{NOTHING}",
            task_id_of(file)
        )));
    }
    Ok(())
}

/// Caso aberto para receber uma gravação.
pub(crate) struct Target<'t> {
    pub tasks: &'t Tasks,
    pub file: &'t Path,
    pub cited: Cited,
    pub dir: PathBuf,
    pub items: MarkItems,
    pub case: Case,
}

/// O que a gravação levou junto e o usuário precisa saber.
pub(crate) struct Saved {
    /// Rodada em que o teste anterior foi guardado.
    #[cfg_attr(not(feature = "painel"), allow(dead_code))]
    pub round: Option<u32>,
    /// Aviso do que o roteiro novo descartou.
    pub discarded: Option<&'static str>,
}

pub(crate) fn open<'t>(
    tasks: &'t Tasks,
    file: &'t Path,
    given: &str,
) -> Result<Target<'t>, WriteError> {
    let cited = cited(tasks, file, given)?;
    let name = &cited.entry.name;
    if !is_valid_evidence_name(name) {
        return Err(WriteError::Conflict(format!(
            "nome de evidência inválido: '{name}'{NOTHING}"
        )));
    }
    let dir = tasks.evidence_dir(file)?;
    let section = tasks.subsection(&cited.content, "evidence_subsection")?;
    let items = mark_items(&evidence_lines(&section, name), true);
    let case = tasks.manual_case(&cited.content, &dir, name)?;
    Ok(Target {
        tasks,
        file,
        cited,
        dir,
        items,
        case,
    })
}

impl Target<'_> {
    /// Uma gravação mudaria a impressão do caso e derrubaria sem aviso a decisão do usuário.
    pub(crate) fn require_undecided(&self) -> Result<(), WriteError> {
        let Cited { entry, content, .. } = &self.cited;
        let found = self.tasks.evidence_content(content, &self.dir, entry)?;
        let reviews = self.tasks.reviews(self.file, content)?;
        if decision_of(&reviews, &entry.name, &found.hashes).is_some() {
            return Err(WriteError::Decided(self.cited.label.clone()));
        }
        Ok(())
    }

    pub(crate) fn require_before(&self) -> Result<(), WriteError> {
        if self.items.before == 0 {
            return Err(WriteError::Invalid(format!(
                "{} não tem 'Antes:'; não há etapa de antes neste caso{NOTHING}",
                self.cited.label
            )));
        }
        Ok(())
    }

    pub(crate) fn receive(
        &self,
        name: &str,
        reader: &mut dyn Read,
        limit: u64,
    ) -> Result<Incoming, WriteError> {
        manual_attachment::receive(&self.case, name, reader, limit).map_err(|error| {
            if is_disk_failure(&error) {
                WriteError::Other(error)
            } else {
                WriteError::Invalid(format!("{error:#}"))
            }
        })
    }

    pub(crate) fn attach(
        &self,
        incoming: Incoming,
        stage: Stage,
        origin: Origin,
    ) -> Result<(Attachment, Saved), WriteError> {
        let round = self.begin_new_test()?;
        let (stored, discarded) = manual_attachment::store(&self.case, incoming, stage, origin)?;
        Ok((stored, Saved { round, discarded }))
    }

    pub(crate) fn set_before(&self, before: Before) -> Result<Saved, WriteError> {
        let round = self.begin_new_test()?;
        let loaded = self.case.update(|progress| {
            progress.before = before;
            Ok(())
        })?;
        Ok(Saved {
            round,
            discarded: loaded.discarded,
        })
    }

    pub(super) fn begin_new_test(&self) -> anyhow::Result<Option<u32>> {
        manual_rounds::begin_new_test(self.tasks, self.file, self.case.name())
    }
}

/// O corpo que acaba antes da hora é defeito do envio, e não da máquina.
fn is_disk_failure(error: &Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|cause| cause.kind() != io::ErrorKind::UnexpectedEof)
}
