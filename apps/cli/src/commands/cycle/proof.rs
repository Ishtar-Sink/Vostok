//! Linha `Prova:` dos critérios de conclusão: a validação única do plano e do ajuste da tarefa, e a
//! marcação dos critérios cuja prova vale (SPEC-111, RF-15 e RF-17).

use anyhow::Result;

use crate::commands::manual_pending::{BLOCKED, TO_TEST};
use crate::commands::task::{
    labeled_commands, parse_evidence_entries, verify_block, ReviewState, TaskDoc, Tasks,
    TestedCode, DEFAULT_EVIDENCE_FROM_VERIFY, DEFAULT_VERIFY_LABEL,
};
use crate::harness::Harness;
use crate::support::{config_get, markdown_subsection};

const PROOF_PREFIX: &str = "Prova:";
const LABEL_PREFIX: &str = "verificação:";
const EVIDENCE_PREFIX: &str = "EV-";
const NO_PROOF: &str = "sem prova ligada";

/// Critério que segue aberto: o número do `task mark-criteria`, se tem `Prova:` e o motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCriterion {
    pub number: usize,
    pub linked: bool,
    pub reason: String,
}

/// Resultado da marcação: os critérios marcados agora e os que seguem abertos.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Marking {
    pub marked: Vec<usize>,
    pub pending: Vec<PendingCriterion>,
}

/// Para onde aponta um item da prova.
#[derive(Debug, PartialEq)]
enum Target {
    Label(String),
    /// Posição na lista de "Evidências", de 1 em diante.
    Evidence(usize),
}

/// Alvo de `verificação:<rótulo>` ou de `EV-NN` escrito como o harness mostra; senão `None`.
fn target(text: &str) -> Option<Target> {
    if let Some(label) = text.strip_prefix(LABEL_PREFIX) {
        return (!label.is_empty()).then(|| Target::Label(label.to_string()));
    }
    let number: usize = text.strip_prefix(EVIDENCE_PREFIX)?.parse().ok()?;
    (number > 0 && evidence_id(number) == text).then_some(Target::Evidence(number))
}

fn evidence_id(number: usize) -> String {
    format!("{EVIDENCE_PREFIX}{number:02}")
}

/// Itens aparados da citação recuada `Prova:`, separados por vírgula; os vazios ficam.
fn proof_items(line: &str) -> Option<Vec<&str>> {
    let items = quoted(line)?.strip_prefix(PROOF_PREFIX)?;
    Some(items.split(',').map(str::trim).collect())
}

fn is_checkbox(line: &str) -> bool {
    ["- [ ] ", "- [x] "].iter().any(|prefix| {
        line.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
    })
}

/// Texto de uma citação recuada ("  > texto").
fn quoted(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    (rest.len() < line.len())
        .then_some(rest)?
        .strip_prefix("> ")
}

fn has_text(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace())
}

/// Os critérios, os rótulos da verificação e o número de evidências da tarefa.
struct Detail {
    subsection: String,
    criteria: String,
    labels: Vec<String>,
    evidences: usize,
}

impl Detail {
    fn read(harness: &Harness, content: &str) -> Result<Self> {
        let config = harness.config_file("tasks.yml");
        let setting = |key: &str| config_get(&config, key);
        let section = setting("execution_section")?;
        let part = |key: &str| -> Result<String> {
            let text = markdown_subsection(content, &section, &setting(key)?).unwrap_or_default();
            Ok(text.trim_end_matches('\n').to_string())
        };
        let label = setting("verify_label").unwrap_or_else(|_| DEFAULT_VERIFY_LABEL.to_string());
        let from_verify = setting("evidence_from_verify")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_FROM_VERIFY.to_string());
        let labels = labeled_commands(&verify_block(&part("verify_subsection")?), &label)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        Ok(Self {
            subsection: setting("done_subsection")?,
            criteria: part("done_subsection")?,
            labels,
            evidences: parse_evidence_entries(&part("evidence_subsection")?, &from_verify).len(),
        })
    }

    fn proof_error(&self, item: &str) -> Option<String> {
        match target(item) {
            None => Some(format!(
                "prova fora do formato ({item}; use {LABEL_PREFIX}<rótulo> ou {EVIDENCE_PREFIX}NN)"
            )),
            Some(Target::Label(label)) if !self.labels.contains(&label) => Some(format!(
                "prova que aponta para um rótulo inexistente na verificação ({item})"
            )),
            Some(Target::Evidence(number)) if number > self.evidences => Some(format!(
                "prova que aponta para uma evidência inexistente ({item})"
            )),
            Some(_) => None,
        }
    }
}

/// Uma linha não vazia de "Concluída quando".
enum Line<'a> {
    Criterion(&'a str),
    Proof(Vec<&'a str>),
    Shown(bool),
    Other(&'a str),
}

/// Classifica `item`; a citação só vale depois de um critério (`after_criterion`).
fn classify<'a>(item: &'a str, shown_prefix: &str, after_criterion: bool) -> Line<'a> {
    if is_checkbox(item) {
        return Line::Criterion(item);
    }
    if !after_criterion {
        return Line::Other(item);
    }
    if let Some(items) = proof_items(item) {
        return Line::Proof(items);
    }
    match quoted(item).and_then(|quote| quote.strip_prefix(shown_prefix)) {
        Some(text) => Line::Shown(has_text(text)),
        None => Line::Other(item),
    }
}

/// Validação de "Concluída quando" do plano e do ajuste: um checkbox por critério com "Como
/// comprovar" numa citação recuada e, opcional, a `Prova:` com alvos que existem. O rótulo sai nas
/// mensagens seguido de `label_end`.
pub(crate) fn done_errors(
    harness: &Harness,
    content: &str,
    label_end: &str,
) -> Result<Vec<String>> {
    let detail = Detail::read(harness, content)?;
    let shown = config_get(&harness.config_file("tasks.yml"), "done_proof_label")?;
    let shown_prefix = format!("{shown}:");
    let sub = &detail.subsection;
    let missing =
        |criterion: &str| format!("'{sub}' com critério sem '{shown}{label_end}': {criterion}");
    let mut errors = Vec::new();
    let mut criterion = "";
    let mut proven = true;
    let mut count = 0;
    for item in detail.criteria.lines().filter(|line| has_text(line)) {
        match classify(item, &shown_prefix, !criterion.is_empty()) {
            Line::Criterion(line) => {
                if !proven {
                    errors.push(missing(criterion));
                }
                (criterion, proven) = (line, false);
                count += 1;
            }
            Line::Proof(items) => errors.extend(
                items
                    .into_iter()
                    .filter_map(|item| detail.proof_error(item))
                    .map(|error| format!("'{sub}' com {error}: {criterion}")),
            ),
            Line::Shown(filled) => proven |= filled,
            Line::Other(line) => errors.push(format!("'{sub}' com linha fora do formato: {line}")),
        }
    }
    if !proven {
        errors.push(missing(criterion));
    }
    if count == 0 && !detail.criteria.is_empty() {
        errors.push(format!(
            "'{sub}' sem nenhum critério no formato de checkbox: - [ ] critério"
        ));
    }
    Ok(errors)
}

/// Critério de "Concluída quando", na ordem da lista, com os itens da `Prova:`, se houver.
struct Criterion<'a> {
    open: bool,
    proofs: Option<Vec<&'a str>>,
}

fn criteria<'a>(text: &'a str, shown_prefix: &str) -> Vec<Criterion<'a>> {
    let mut list: Vec<Criterion> = Vec::new();
    for item in text.lines().filter(|line| has_text(line)) {
        match classify(item, shown_prefix, !list.is_empty()) {
            Line::Criterion(line) => list.push(Criterion {
                open: line.starts_with("- [ ] "),
                proofs: None,
            }),
            Line::Proof(items) => {
                if let Some(last) = list.last_mut() {
                    last.proofs = Some(items);
                }
            }
            Line::Shown(_) | Line::Other(_) => {}
        }
    }
    list
}

/// O que decide se um item da prova vale.
struct Proofs {
    detail: Detail,
    tested: TestedCode,
    reviews: Vec<ReviewState>,
    evidence_passed: bool,
}

impl Proofs {
    /// Motivo de o item não valer; `None` quando vale.
    fn reason(&self, item: &str) -> Option<String> {
        if let Some(error) = self.detail.proof_error(item) {
            return Some(error);
        }
        let untested = match self.tested {
            TestedCode::Unknown => Some("os testes da tarefa ainda não passaram"),
            TestedCode::CodeChanged => Some("o código de \"Mudar\" mudou depois dos testes"),
            TestedCode::ChecksChanged => {
                Some("a Verificação ou o Baseline mudou depois dos testes")
            }
            TestedCode::Same => None,
        };
        if let Some(reason) = untested {
            return Some(reason.to_string());
        }
        match target(item) {
            Some(Target::Evidence(number)) => self.evidence_reason(number),
            _ => None,
        }
    }

    fn evidence_reason(&self, number: usize) -> Option<String> {
        let id = evidence_id(number);
        let review = self.reviews.get(number - 1)?;
        match review.status {
            "conferida" => None,
            "sem aval" if self.evidence_passed => None,
            "sem aval" => Some(format!("{id}: a etapa de evidências ainda não passou")),
            "recusada" => Some(format!("{id} foi recusada: {}", review.reason)),
            "não gerada" => Some(format!("{id} ainda não foi gerada")),
            TO_TEST => Some(format!("{id} falta testar")),
            BLOCKED => Some(format!("{id} está bloqueada: {}", review.reason)),
            _ => Some(format!("{id} espera a conferência do usuário")),
        }
    }

    /// O critério aberto `number` vira marcado ou pendente com os motivos, sem repetição seguida.
    fn judge(&self, number: usize, criterion: &Criterion, marking: &mut Marking) {
        let Some(items) = &criterion.proofs else {
            marking.pending.push(PendingCriterion {
                number,
                linked: false,
                reason: NO_PROOF.to_string(),
            });
            return;
        };
        let mut reasons: Vec<String> = items.iter().filter_map(|item| self.reason(item)).collect();
        reasons.dedup();
        if reasons.is_empty() {
            marking.marked.push(number);
            return;
        }
        marking.pending.push(PendingCriterion {
            number,
            linked: true,
            reason: reasons.join("; "),
        });
    }
}

/// Marca uma vez os critérios abertos cuja prova vale inteira e lista os demais, sem imprimir e
/// sem desmarcar; sem nenhum critério a marcar, nada é gravado.
pub fn mark_proven(harness: &Harness, spec: &str, task: &str) -> Result<Marking> {
    let tasks = Tasks::new(harness.clone())?;
    let file = tasks.find_task(spec, task)?;
    let doc = TaskDoc::at(&file);
    let content = doc.text()?;
    let shown = config_get(&harness.config_file("tasks.yml"), "done_proof_label")?;
    let proofs = Proofs {
        detail: Detail::read(harness, &content)?,
        tested: tasks.tested_code(&file)?,
        reviews: tasks.evidence_review_list(&file)?,
        evidence_passed: doc.get("evidence_result").unwrap_or_default() == "passed",
    };
    let mut marking = Marking::default();
    let list = criteria(&proofs.detail.criteria, &format!("{shown}:"));
    for (index, criterion) in list.iter().enumerate() {
        if criterion.open {
            proofs.judge(index + 1, criterion, &mut marking);
        }
    }
    if !marking.marked.is_empty() {
        tasks.write_marks(spec, task, &marking.marked)?;
    }
    Ok(marking)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkboxes_and_quotes() {
        assert!(is_checkbox("- [ ] critério"));
        assert!(is_checkbox("- [x] critério"));
        assert!(!is_checkbox("- [ ]  critério"));
        assert_eq!(quoted("  > Como comprovar: x"), Some("Como comprovar: x"));
        assert_eq!(quoted("> sem recuo"), None);
    }

    #[test]
    fn proof_targets_follow_the_formats() {
        assert_eq!(
            target("verificação:testes.txt"),
            Some(Target::Label("testes.txt".to_string()))
        );
        assert_eq!(target("EV-02"), Some(Target::Evidence(2)));
        for text in [
            "",
            "verificação:",
            "EV-00",
            "EV-2",
            "EV-02.",
            "testes.txt",
            "ev-02",
        ] {
            assert_eq!(target(text), None, "{text:?}");
        }
    }
}
