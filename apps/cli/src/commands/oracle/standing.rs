//! Quando uma evidência pede conferência e se a conferência gravada ainda vale para o que está na
//! pasta (SPEC-110, RF-13 a RF-16, RN-05, RN-06).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::definition::{self, Oracle};
use super::verdict::Stored;
use super::{approved, verdict_of, MARK_KEY, MARK_VALUE};
use crate::commands::evidence_tests::awaits_user;
use crate::commands::review_file::{latest, ReviewMark, ReviewRecord};
use crate::commands::review_hash::ContentState;
use crate::commands::task::{
    evidence_id, review_is_valid, status_of, utc_now, EvidenceEntry, EvidenceKinds, ReviewOrigin,
    TaskDoc, Tasks,
};

pub(crate) const APPROVED_TEXT: &str = "aprovada pela máquina";
pub(super) const EXPIRED_TEXT: &str = "mudou depois da aprovação da máquina";

/// Lê só a marca: a lista do painel também passa por aqui, inclusive em tarefa sem todas as partes.
pub(super) fn is_marked(file: &Path) -> bool {
    TaskDoc::at(file)
        .get(MARK_KEY)
        .is_ok_and(|value| value == MARK_VALUE)
}

/// Tarefa marcada, aberta e sob o aval, ativo ou parado: o arquivo na pasta não basta. O status vem
/// antes porque a pasta arquivada não resolve para spec e tarefa, e o painel também a lê.
pub(super) fn covered(tasks: &Tasks, file: &Path) -> Result<bool> {
    if !tasks.reviewing_status(file) || !is_marked(file) {
        return Ok(false);
    }
    Ok(approved::under_aval(tasks, file).unwrap_or(false))
}

/// Diz quais evidências da tarefa pedem conferência. Sob o aval a resposta é de cada evidência, e não
/// só do tipo dela: o que a máquina não decide espera o usuário mesmo fora da configuração.
pub(crate) struct Demand {
    kinds: Vec<String>,
    covered: Option<Covered>,
    /// Recusas do usuário que valem numa tarefa concluída: a reabertura não se completou.
    refused: BTreeSet<String>,
}

struct Covered {
    dir: PathBuf,
    types: EvidenceKinds,
    history: Vec<ReviewRecord>,
}

impl Demand {
    pub(crate) fn of(tasks: &Tasks, file: &Path) -> Result<Demand> {
        let covered = if covered(tasks, file)? {
            Some(Covered {
                dir: tasks.evidence_dir(file)?,
                types: tasks.evidence_kinds(),
                history: tasks.history(file, &tasks.review_content(file)?)?,
            })
        } else {
            None
        };
        Ok(Demand {
            kinds: tasks.review_kinds(),
            covered,
            refused: refused_in_done(tasks, file)?,
        })
    }

    pub(crate) fn asks(&self, entry: &EvidenceEntry) -> bool {
        awaits_user(entry, &self.kinds)
            || self.refused.contains(&entry.name)
            || self
                .covered
                .as_ref()
                .is_some_and(|covered| covered.asks(entry))
    }
}

/// Só as do arquivo recusado: depois de trocado, a recusa já não é sobre o que está na pasta.
fn refused_in_done(tasks: &Tasks, file: &Path) -> Result<BTreeSet<String>> {
    if status_of(file) != tasks.status.done {
        return Ok(BTreeSet::new());
    }
    let dir = tasks.evidence_dir(file)?;
    let content = tasks.review_content(file)?;
    let reviews = tasks.reviews(file, &content)?;
    let mut refused = BTreeSet::new();
    for entry in tasks.evidence_entries(&content)? {
        let rejection = reviews.iter().find(|record| {
            record.name == entry.name && record.mark == ReviewMark::Rejected && is_from_user(record)
        });
        let Some(record) = rejection else {
            continue;
        };
        let found = tasks.evidence_content(&content, &dir, &entry)?;
        if found.hashes.matches(&record.hash) {
            refused.insert(entry.name);
        }
    }
    Ok(refused)
}

impl Covered {
    /// Pela definição, e não pelo veredicto, para a sem arquivo também contar como não gerada.
    fn asks(&self, entry: &EvidenceEntry) -> bool {
        let class = definition::class_of(entry, &self.types);
        let has_companion = definition::companion_of(&self.dir, &entry.name).is_file();
        let oracle = definition::oracle_of(entry, class, has_companion);
        entry.kind == self.types.manual
            || oracle == Ok(Oracle::Humano)
            || rejected_before(&self.history, &entry.name)
    }
}

fn is_machine_approval(record: &ReviewRecord) -> bool {
    record.mark == ReviewMark::Accepted && record.origin == ReviewOrigin::Oraculo.as_str()
}

/// A aprovação da máquina vale para o arquivo, o acompanhante e a definição que ela julgou.
fn still_holds(
    tasks: &Tasks,
    dir: &Path,
    (id, entry): (&str, &EvidenceEntry),
    record: &ReviewRecord,
) -> Result<bool> {
    let path = dir.join(&entry.name);
    if !path.is_file() || !tasks.review_hashes(&fs::read(&path)?).matches(&record.hash) {
        return Ok(false);
    }
    let Some(stored) = Stored::read(dir, id)? else {
        return Ok(false);
    };
    Ok(verdict_of(tasks, dir, id, entry)?.still_holds(&stored))
}

/// Aprovações da máquina que não valem mais, com o ID atual da evidência.
fn expired_among(
    tasks: &Tasks,
    file: &Path,
    current: &[ReviewRecord],
) -> Result<Vec<(String, ReviewRecord)>> {
    let has_approval = current.iter().any(is_machine_approval);
    if !has_approval || !tasks.reviewing_status(file) || !is_marked(file) {
        return Ok(Vec::new());
    }
    let content = tasks.review_content(file)?;
    let dir = tasks.evidence_dir(file)?;
    let mut expired = Vec::new();
    for (index, entry) in tasks.evidence_entries(&content)?.iter().enumerate() {
        let approval = current
            .iter()
            .find(|record| record.name == entry.name && is_machine_approval(record));
        let Some(record) = approval else {
            continue;
        };
        let id = evidence_id(index);
        if !still_holds(tasks, &dir, (&id, entry), record)? {
            expired.push((id, record.clone()));
        }
    }
    Ok(expired)
}

/// Lê o histórico porque `Tasks::reviews` já tira as vencidas.
fn expired_records(tasks: &Tasks, file: &Path) -> Result<Vec<(String, ReviewRecord)>> {
    let history = tasks.history(file, &tasks.review_content(file)?)?;
    expired_among(tasks, file, &latest(history))
}

/// Conferências vigentes sem as aprovações vencidas da máquina.
pub(crate) fn without_expired(
    tasks: &Tasks,
    file: &Path,
    reviews: Vec<ReviewRecord>,
) -> Result<Vec<ReviewRecord>> {
    let expired = expired_among(tasks, file, &reviews)?;
    let is_expired =
        |record: &ReviewRecord| expired.iter().any(|(_, other)| other.name == record.name);
    Ok(reviews
        .into_iter()
        .filter(|record| !is_expired(record))
        .collect())
}

/// `(id, arquivo)` de cada aprovação vencida, para a tarefa não concluir com ela.
pub(super) fn expired(tasks: &Tasks, file: &Path) -> Result<Vec<(String, String)>> {
    Ok(expired_records(tasks, file)?
        .into_iter()
        .map(|(id, record)| (id, record.name))
        .collect())
}

/// Retira as vencidas entre `names`, ou todas sem ele, antes de o veredicto novo ser gravado: com
/// ele, a linha velha voltaria a valer sozinha, até sem aval (RN-06). O resultado volta a `pending`
/// porque, com a linha retirada, a vencida deixa de aparecer no `finish` sem aval.
pub(super) fn retire(tasks: &Tasks, file: &Path, names: Option<&BTreeSet<String>>) -> Result<()> {
    let mut expired = expired_records(tasks, file)?;
    expired.retain(|(_, record)| names.is_none_or(|names| names.contains(&record.name)));
    if expired.is_empty() {
        return Ok(());
    }
    for (id, record) in expired {
        let withdrawn = ReviewRecord {
            id,
            mark: ReviewMark::Withdrawn,
            date: utc_now(),
            text: EXPIRED_TEXT.to_string(),
            ..record
        };
        tasks.append_review(file, withdrawn)?;
    }
    let doc = TaskDoc::at(file);
    if doc.get("evidence_result")? == "passed" {
        doc.set("evidence_result", "pending")?;
    }
    Ok(())
}

/// A recusa vale em qualquer ponto do histórico: o ajuste e o aceite posterior não a apagam (RN-05).
pub(super) fn rejected_before(history: &[ReviewRecord], name: &str) -> bool {
    history
        .iter()
        .any(|record| record.name == name && record.mark == ReviewMark::Rejected)
}

/// O que a tarefa pede de conferência e o que já foi decidido.
pub(super) struct Scene {
    pub(super) dir: PathBuf,
    content: String,
    pub(super) entries: Vec<EvidenceEntry>,
    demand: Demand,
    pub(super) history: Vec<ReviewRecord>,
    reviews: Vec<ReviewRecord>,
}

impl Scene {
    pub(super) fn read(tasks: &Tasks, file: &Path) -> Result<Scene> {
        let content = tasks.review_content(file)?;
        Ok(Scene {
            dir: tasks.evidence_dir(file)?,
            entries: tasks.evidence_entries(&content)?,
            demand: Demand::of(tasks, file)?,
            history: tasks.history(file, &content)?,
            reviews: tasks.reviews(file, &content)?,
            content,
        })
    }

    /// Estado do que ainda pede conferência; `None` sem nada a conferir.
    pub(super) fn to_decide(
        &self,
        tasks: &Tasks,
        entry: &EvidenceEntry,
    ) -> Result<Option<ContentState>> {
        if !self.demand.asks(entry) {
            return Ok(None);
        }
        let found = tasks.evidence_content(&self.content, &self.dir, entry)?;
        let valid = review_is_valid(&self.reviews, &entry.name, &found.hashes);
        Ok((!valid).then_some(found.state))
    }
}

/// A conferência só acompanha a cópia até a tarefa marcada quando foi do usuário: a da máquina ou do
/// agente viraria uma conferência sem aval, e a de outra tarefa não desfaz a recusa desta (RN-01,
/// RN-03, RN-05).
pub(crate) fn may_carry(
    tasks: &Tasks,
    file: &Path,
    name: &str,
    source: &ReviewRecord,
) -> Result<bool> {
    if source.origin == ReviewOrigin::Oraculo.as_str() {
        return Ok(false);
    }
    if !is_marked(file) {
        return Ok(true);
    }
    let history = tasks.history(file, &tasks.review_content(file)?)?;
    if rejected_before(&history, name) {
        return Ok(false);
    }
    if source.origin != ReviewOrigin::Reaproveitada.as_str() {
        return Ok(is_from_user(source));
    }
    let cited = cited_review(tasks, source)?;
    Ok(cited.is_some_and(|cited| is_from_user(&cited) && source.hash.starts_with(&cited.hash)))
}

pub(super) fn is_from_user(record: &ReviewRecord) -> bool {
    [ReviewOrigin::Chat.as_str(), ReviewOrigin::Painel.as_str()].contains(&record.origin.as_str())
}

/// A conferência que o texto `reaproveitada de <spec> <tarefa> <EV-NN>` cita.
fn cited_review(tasks: &Tasks, record: &ReviewRecord) -> Result<Option<ReviewRecord>> {
    let cited: Vec<&str> = record.text.split_whitespace().collect();
    match cited.as_slice() {
        ["reaproveitada", "de", spec, task, id] => tasks.accepted_in(spec, task, id),
        _ => Ok(None),
    }
}
