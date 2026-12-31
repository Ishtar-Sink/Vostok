//! A situação de cada evidência da história e a versão do que foi mostrado (SPEC-115, RF-12 e CB-21).

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::commands::evidence_tests::COVERS_FIELD;
use crate::commands::manual_pending::{self, BLOCKED, TO_TEST};
use crate::commands::manual_report::decision_of;
use crate::commands::oracle::definition::{class_of, Class};
use crate::commands::oracle::standing::Demand;
use crate::commands::oracle::{self, watch_list};
use crate::commands::plan::id_list;
use crate::commands::review_file::{ReviewMark, ReviewRecord};
use crate::commands::review_hash::{ContentState, EvidenceContent};
use crate::commands::shown_version::version_of;
use crate::commands::task::{
    evidence_id, rejected_of, EvidenceEntry, EvidenceKinds, ReviewOrigin, ReviewState, Tasks,
};

use super::state::{Member, Standing};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Situation {
    Blocked,
    ToTest,
    Rejected,
    Absent,
    Accepted,
    /// Print que só a máquina aprovou e o usuário ainda não olhou.
    Unseen,
    Machine,
    Failed,
    ToReview,
    Generated,
}

impl Situation {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Blocked => "blocked",
            Self::ToTest => "to_test",
            Self::Rejected => "rejected",
            Self::Absent => "absent",
            Self::Accepted => "accepted",
            Self::Unseen => "unseen",
            Self::Machine => "machine",
            Self::Failed => "failed",
            Self::ToReview => "to_review",
            Self::Generated => "generated",
        }
    }

    /// Espera uma correção ou uma decisão. A não gerada não conta: a tarefa concluída não a gera mais.
    fn is_owed(self) -> bool {
        matches!(
            self,
            Self::Blocked | Self::ToTest | Self::Rejected | Self::Failed | Self::ToReview
        )
    }

    fn label(self, is_print: bool) -> &'static str {
        match (self, is_print) {
            (Self::Blocked, false) => "bloqueada",
            (Self::Blocked, true) => "bloqueado",
            (Self::ToTest, _) => "por testar",
            (Self::Rejected, false) => "recusada",
            (Self::Rejected, true) => "recusado",
            (Self::Absent, false) => "não gerada",
            (Self::Absent, true) => "não gerado",
            (Self::Accepted, false) => "aceita",
            (Self::Accepted, true) => "aceito",
            (Self::Unseen, _) => "aprovado pela máquina, ainda não olhado",
            (Self::Machine, false) => "aprovada pela máquina",
            (Self::Machine, true) => "aprovado pela máquina",
            (Self::Failed, false) => "reprovada",
            (Self::Failed, true) => "reprovado",
            (Self::ToReview, _) => "por conferir",
            (Self::Generated, false) => "gerada",
            (Self::Generated, true) => "gerado",
        }
    }
}

/// Uma evidência de uma tarefa da história.
pub(crate) struct Proof {
    pub(crate) task: String,
    pub(crate) id: String,
    pub(crate) file: String,
    pub(crate) title: String,
    pub(crate) kind: &'static str,
    pub(crate) covers: Vec<String>,
    pub(crate) situation: Situation,
    hash: Option<String>,
}

impl Proof {
    pub(super) fn label(&self) -> &'static str {
        self.situation.label(self.kind == Class::Image.label())
    }

    pub(super) fn covers_any(&self, tests: &[String]) -> bool {
        self.covers.iter().any(|id| tests.contains(id))
    }
}

/// As provas da história e a versão que o usuário decide.
pub(crate) struct Sheet {
    pub(crate) proofs: Vec<Proof>,
    pub(crate) version: String,
}

impl Sheet {
    /// A tarefa cancelada fica de fora: ela não entregou nada.
    pub(crate) fn of(tasks: &Tasks, standing: &Standing) -> Result<Self> {
        let mut proofs = Vec::new();
        for member in standing.members.iter().filter(|member| !member.cancelled) {
            let found = Scene::read(tasks, member).and_then(|scene| scene.proofs(&member.id));
            let task = &member.id;
            proofs.extend(
                found.with_context(|| format!("não foi possível ler as evidências de {task}"))?,
            );
        }
        Ok(Self {
            version: version(standing, &proofs),
            proofs,
        })
    }

    pub(crate) fn unseen(&self) -> Vec<&Proof> {
        let is_unseen = |proof: &&Proof| proof.situation == Situation::Unseen;
        self.proofs.iter().filter(is_unseen).collect()
    }

    /// O que impede o aceite: as tarefas abertas e as evidências que faltam resolver.
    pub(crate) fn blockers(&self, standing: &Standing) -> Vec<String> {
        if standing.members.is_empty() {
            return vec!["a história não tem tarefas".to_string()];
        }
        let open = standing.members.iter().filter(|member| !member.closed);
        let open = open.map(|member| format!("{} ({}): tarefa aberta", member.id, member.status));
        let owed = self.proofs.iter().filter(|proof| proof.situation.is_owed());
        let owed = owed.map(|proof| {
            let (task, id, file) = (&proof.task, &proof.id, &proof.file);
            format!("{task} {id} {file} ({}, {})", proof.kind, proof.label())
        });
        open.chain(owed).collect()
    }
}

/// O que é lido uma vez só para todas as evidências da tarefa.
struct Scene<'a> {
    tasks: &'a Tasks,
    member: &'a Member,
    content: String,
    dir: PathBuf,
    entries: Vec<EvidenceEntry>,
    kinds: EvidenceKinds,
    reviews: Vec<ReviewRecord>,
    demand: Demand,
    /// Na ordem de `entries`; o caso manual ilegível não esconde os outros.
    states: Vec<ReviewState>,
    refused: Vec<String>,
    unseen: BTreeSet<String>,
}

impl<'a> Scene<'a> {
    fn read(tasks: &'a Tasks, member: &'a Member) -> Result<Self> {
        let folder = &member.folder;
        let content = tasks.review_content(folder)?;
        let unseen = watch_list::unseen(tasks, folder)?;
        Ok(Self {
            dir: tasks.evidence_dir(folder)?,
            entries: tasks.evidence_entries(&content)?,
            kinds: tasks.evidence_kinds(),
            reviews: tasks.reviews(folder, &content)?,
            demand: Demand::of(tasks, folder)?,
            states: manual_pending::states(tasks, folder)?,
            refused: rejected_of(folder),
            unseen: unseen
                .into_iter()
                .filter(|item| item.refusal.is_none())
                .map(|item| item.file)
                .collect(),
            tasks,
            member,
            content,
        })
    }

    fn proofs(&self, task: &str) -> Result<Vec<Proof>> {
        let numbered = self.entries.iter().enumerate();
        numbered
            .map(|(index, entry)| self.proof(task, index, entry))
            .collect()
    }

    fn proof(&self, task: &str, index: usize, entry: &EvidenceEntry) -> Result<Proof> {
        let found = self
            .tasks
            .evidence_content(&self.content, &self.dir, entry)
            .ok();
        let covers = entry.fields.get(COVERS_FIELD);
        Ok(Proof {
            situation: self.situation(index, entry, found.as_ref())?,
            task: task.to_string(),
            id: evidence_id(index),
            file: entry.name.clone(),
            title: watch_list::title_of(entry),
            kind: self.kind(entry),
            covers: covers.map(|ids| id_list(ids)).unwrap_or_default(),
            hash: found
                .map(|found| found.hashes.current)
                .filter(|hash| !hash.is_empty()),
        })
    }

    fn kind(&self, entry: &EvidenceEntry) -> &'static str {
        match class_of(entry, &self.kinds) {
            Class::Text if entry.kind == self.kinds.diff => "diff",
            Class::Text => "log",
            class => class.label(),
        }
    }

    /// Sem `found`, o conteúdo não pôde ser lido e a evidência fica por conferir.
    fn situation(
        &self,
        index: usize,
        entry: &EvidenceEntry,
        found: Option<&EvidenceContent>,
    ) -> Result<Situation> {
        if let Some(situation) = self.owed_by_user(index) {
            return Ok(situation);
        }
        let review = found.and_then(|found| decision_of(&self.reviews, &entry.name, &found.hashes));
        let mark = review.map(|record| record.mark);
        if mark == Some(ReviewMark::Blocked) {
            return Ok(Situation::Blocked);
        }
        if mark == Some(ReviewMark::Rejected) || self.refused.contains(&entry.name) {
            return Ok(Situation::Rejected);
        }
        let Some(found) = found else {
            return Ok(Situation::ToReview);
        };
        // O caso manual pode ser aceito sem anexo: a decisão vale antes da falta do arquivo.
        if let Some(record) = review {
            return Ok(self.approved(record));
        }
        if found.state == ContentState::Absent {
            return Ok(Situation::Absent);
        }
        self.undecided(&evidence_id(index), entry)
    }

    /// O caso manual que só o usuário resolve.
    fn owed_by_user(&self, index: usize) -> Option<Situation> {
        match self.states.get(index)?.status {
            BLOCKED => Some(Situation::Blocked),
            TO_TEST => Some(Situation::ToTest),
            _ => None,
        }
    }

    fn approved(&self, record: &ReviewRecord) -> Situation {
        if record.origin != ReviewOrigin::Oraculo.as_str() {
            Situation::Accepted
        } else if self.unseen.contains(&record.name) {
            Situation::Unseen
        } else {
            Situation::Machine
        }
    }

    fn undecided(&self, id: &str, entry: &EvidenceEntry) -> Result<Situation> {
        if oracle::fails(self.tasks, &self.member.folder, id, entry)? {
            return Ok(Situation::Failed);
        }
        if self.demand.asks(entry) {
            return Ok(Situation::ToReview);
        }
        Ok(Situation::Generated)
    }
}

/// Muda com os critérios, o estado das tarefas, as evidências e as decisões sobre elas. O título, o
/// valor e as decisões da história ficam de fora: o aceite não muda o que foi aceito.
fn version(standing: &Standing, proofs: &[Proof]) -> String {
    let record = &standing.record;
    let mut lines = vec![format!("história\t{}", record.id)];
    lines.extend(record.criteria.iter().map(|criterion| {
        let tests = criterion.tests.join(" ");
        format!(
            "critério\t{}\t{}\t{}\t{tests}",
            criterion.given, criterion.when, criterion.then
        )
    }));
    let members = standing.members.iter();
    lines.extend(members.map(|member| format!("tarefa\t{}\t{}", member.id, member.status)));
    lines.extend(proofs.iter().map(|proof| {
        let hash = proof.hash.as_deref().unwrap_or("-");
        let situation = proof.situation.as_str();
        format!(
            "evidência\t{}\t{}\t{}\t{hash}\t{situation}",
            proof.task, proof.id, proof.file
        )
    }));
    version_of(lines.join("\n").as_bytes())
}
