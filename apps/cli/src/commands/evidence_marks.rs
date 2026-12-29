//! Marcas por item do Deve:, do Antes: e das Bordas: na conferência: leitura do --marcas, do corpo do painel e da célula do conferencias.md, e a regra do aceite e da recusa (SPEC-105, RF-37, RF-38, RF-39; SPEC-135).

use std::fmt;

use anyhow::{bail, Result};

use super::evidence_fields::{BEFORE_FIELD, EDGES_FIELD, MUST_FIELD};
use super::manual_block;
use super::oracle::standing::APPROVED_TEXT;
use super::task::{ReviewAction, ReviewOrigin};

const NOTHING: &str = "; nada foi registrado";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ok,
    Failed,
    NotApplicable,
    /// O item não pôde ser testado.
    Blocked,
}

impl Mark {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "falhou",
            Self::NotApplicable => "na",
            Self::Blocked => "bloqueado",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Ok, Self::Failed, Self::NotApplicable, Self::Blocked]
            .into_iter()
            .find(|mark| mark.as_str() == text)
    }
}

/// Lista da evidência que recebe marca; a ordem é a da célula "Marcas".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkList {
    Must,
    Before,
    Edges,
}

impl MarkList {
    const ALL: [Self; 3] = [Self::Must, Self::Before, Self::Edges];

    fn prefix(self) -> &'static str {
        match self {
            Self::Must => "",
            Self::Before => "A",
            Self::Edges => "B",
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Must => MUST_FIELD,
            Self::Before => BEFORE_FIELD,
            Self::Edges => EDGES_FIELD,
        }
    }
}

/// Item marcado, escrito `1` no `Deve:`, `A1` no `Antes:` e `B1` nas `Bordas:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkItem {
    pub list: MarkList,
    pub number: usize,
}

impl MarkItem {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (list, digits) = match text.split_at_checked(1) {
            Some(("A", rest)) => (MarkList::Before, rest),
            Some(("B", rest)) => (MarkList::Edges, rest),
            _ => (MarkList::Must, text),
        };
        item_number(digits).map(|number| Self { list, number })
    }
}

impl fmt::Display for MarkItem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}{}", self.list.prefix(), self.number)
    }
}

/// Quantidade de itens de cada lista da evidência.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkItems {
    pub before: usize,
    pub must: usize,
    pub edges: usize,
}

impl MarkItems {
    pub(crate) fn of(self, list: MarkList) -> usize {
        match list {
            MarkList::Must => self.must,
            MarkList::Before => self.before,
            MarkList::Edges => self.edges,
        }
    }

    /// Itens que o aceite exige marcados: o `Antes:` é opcional.
    fn required(self) -> Vec<MarkItem> {
        [MarkList::Must, MarkList::Edges]
            .into_iter()
            .flat_map(|list| (1..=self.of(list)).map(move |number| MarkItem { list, number }))
            .collect()
    }
}

/// Marca de cada item, sempre em ordem de item e sem item repetido.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks(Vec<(MarkItem, Mark)>);

/// Número de item escrito de um jeito só: dígitos, sem sinal nem zero à esquerda.
fn item_number(text: &str) -> Option<usize> {
    let canonical = !text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit());
    canonical.then(|| text.parse().ok()).flatten()
}

fn collect(pairs: &[(&str, &str)]) -> std::result::Result<Marks, String> {
    let mut marks: Vec<(MarkItem, Mark)> = Vec::new();
    for (item, mark) in pairs {
        let Some(key) = MarkItem::parse(item) else {
            return Err(format!(
                "item inválido nas marcas: '{item}' (use o número do item do 'Deve:', a partir de 1, ou A1 para 'Antes:' e B1 para 'Bordas:'){NOTHING}"
            ));
        };
        let Some(mark) = Mark::parse(mark) else {
            return Err(format!(
                "marca inválida no item {key}: '{mark}' (use ok, falhou, na ou bloqueado){NOTHING}"
            ));
        };
        if marks.iter().any(|(seen, _)| *seen == key) {
            return Err(format!("item {key} repetido nas marcas{NOTHING}"));
        }
        marks.push((key, mark));
    }
    marks.sort_by_key(|(item, _)| *item);
    Ok(Marks(marks))
}

pub(super) fn listed(items: &[MarkItem]) -> String {
    let items: Vec<String> = items.iter().map(MarkItem::to_string).collect();
    items.join(", ")
}

impl Marks {
    /// Texto do `--marcas`: `1:ok,2:falhou,3:na`, com espaços livres em volta de `,` e `:`.
    pub fn parse_option(text: &str) -> std::result::Result<Self, String> {
        let mut pairs = Vec::new();
        for pair in text.split(',').map(str::trim) {
            let Some((item, mark)) = pair.split_once(':') else {
                return Err(format!(
                    "marcas fora do formato: '{pair}' (use item:marca separados por vírgula, como \"1:ok,2:falhou,3:na\"){NOTHING}"
                ));
            };
            pairs.push((item.trim(), mark.trim()));
        }
        collect(&pairs)
    }

    /// Célula "Marcas" do `conferencias.md`; `None` para a célula malformada.
    pub fn parse_cell(text: &str) -> Option<Self> {
        let pairs: Option<Vec<(&str, &str)>> = text
            .split_whitespace()
            .map(|pair| pair.split_once(':'))
            .collect();
        collect(&pairs?).ok()
    }

    /// Objeto `marcas` do corpo do painel; o objeto vazio vale nenhuma marca.
    #[cfg(feature = "painel")]
    pub(crate) fn from_json(
        value: &serde_json::Value,
    ) -> std::result::Result<Option<Self>, String> {
        let Some(object) = value.as_object() else {
            return Err(format!(
                "'marcas' fora do formato (use {{\"1\": \"ok\", \"2\": \"falhou\"}}){NOTHING}"
            ));
        };
        if object.is_empty() {
            return Ok(None);
        }
        let texts: Vec<(&str, String)> = object
            .iter()
            .map(|(item, mark)| {
                let text = mark.as_str().map(str::to_string);
                (item.as_str(), text.unwrap_or_else(|| mark.to_string()))
            })
            .collect();
        let pairs: Vec<(&str, &str)> = texts
            .iter()
            .map(|(item, mark)| (*item, mark.as_str()))
            .collect();
        collect(&pairs).map(Some)
    }

    /// As marcas que `keep` aceita, na mesma ordem.
    #[cfg(feature = "painel")]
    pub(crate) fn only(&self, keep: impl Fn(MarkItem, Mark) -> bool) -> Self {
        let kept = self.0.iter().filter(|(item, mark)| keep(*item, *mark));
        Self(kept.copied().collect())
    }

    pub fn cell(&self) -> String {
        let pairs: Vec<String> = self
            .0
            .iter()
            .map(|(item, mark)| format!("{item}:{}", mark.as_str()))
            .collect();
        pairs.join(" ")
    }

    pub(crate) fn mark_of(&self, item: MarkItem) -> Option<Mark> {
        let found = self.0.iter().find(|(key, _)| *key == item);
        found.map(|(_, mark)| *mark)
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = MarkItem> + '_ {
        self.0.iter().map(|(item, _)| *item)
    }

    pub(super) fn with(&self, mark: Mark) -> Vec<MarkItem> {
        self.0
            .iter()
            .filter(|(_, given)| *given == mark)
            .map(|(item, _)| *item)
            .collect()
    }

    /// Itens com falha que contam: no `Antes:` a falha é o esperado.
    pub(super) fn failed(&self) -> Vec<MarkItem> {
        let mut failed = self.with(Mark::Failed);
        failed.retain(|item| item.list != MarkList::Before);
        failed
    }
}

/// Marcas do `--marcas`, que vale só para uma evidência, em `--reviewed` ou em `--rejected`.
pub(crate) fn given_marks(
    option: Option<&str>,
    reviewed: &[String],
    rejected: Option<&str>,
) -> Result<Option<Marks>> {
    let Some(text) = option else {
        return Ok(None);
    };
    if reviewed.is_empty() && rejected.is_none() {
        bail!("--marcas vale só com --reviewed ou --rejected{NOTHING}");
    }
    if reviewed.len() > 1 {
        bail!("--marcas vale para uma evidência por vez; confira cada uma num comando{NOTHING}");
    }
    Marks::parse_option(text)
        .map(Some)
        .map_err(anyhow::Error::msg)
}

/// O que a regra das marcas precisa saber de uma conferência.
pub(crate) struct MarkCheck<'a> {
    pub marks: Option<&'a Marks>,
    pub action: ReviewAction,
    pub origin: ReviewOrigin,
    /// `<EV-NN> <arquivo>`, citado nas recusas.
    pub label: &'a str,
    pub items: MarkItems,
    /// Evidência manual: só ela pode ficar bloqueada.
    pub manual: bool,
    pub text: String,
}

fn missing_marks(label: &str, items: MarkItems, missing: &[MarkItem]) -> String {
    let edges = if items.edges > 0 {
        " e das 'Bordas:'"
    } else {
        ""
    };
    format!(
        "{label}: o aceite exige a marca de cada item do 'Deve:'{edges}; sem marca: {}; use --marcas \"1:ok,2:na\"{NOTHING}",
        listed(missing)
    )
}

/// Recusa marcas numa evidência sem lista marcável ou de um item que ela não tem.
pub(crate) fn known_items(
    marks: &Marks,
    label: &str,
    items: MarkItems,
) -> std::result::Result<(), String> {
    if MarkList::ALL.iter().all(|list| items.of(*list) == 0) {
        return Err(format!(
            "{label} não tem 'Deve:'; confira sem marcas{NOTHING}"
        ));
    }
    let unknown = |item: &&MarkItem| item.number > items.of(item.list);
    let Some(item) = marks.0.iter().map(|(item, _)| item).find(unknown) else {
        return Ok(());
    };
    let (field, prefix, total) = (item.list.field(), item.list.prefix(), items.of(item.list));
    if total == 0 {
        return Err(format!(
            "{label} não tem '{field}:' em lista; tire a marca {item}{NOTHING}"
        ));
    }
    Err(format!(
        "{label} não tem o item {item} no '{field}:' (itens de {prefix}1 a {prefix}{total}){NOTHING}"
    ))
}

/// O aceite pede o `Deve:` e as `Bordas:` marcados sem falha, e nada bloqueado.
fn acceptable(marks: &Marks, label: &str, items: MarkItems) -> std::result::Result<(), String> {
    let failed = marks.failed();
    if !failed.is_empty() {
        return Err(format!(
            "{label}: aceite com falha nos itens: {}; recuse com --rejected e --motivo{NOTHING}",
            listed(&failed)
        ));
    }
    let blocked = marks.with(Mark::Blocked);
    if !blocked.is_empty() {
        return Err(format!(
            "{label}: aceite com bloqueio nos itens: {}; refaça o teste deles antes de aceitar{NOTHING}",
            listed(&blocked)
        ));
    }
    let mut missing = items.required();
    missing.retain(|item| marks.0.iter().all(|(marked, _)| marked != item));
    if missing.is_empty() {
        return Ok(());
    }
    Err(missing_marks(label, items, &missing))
}

/// O bloqueio que acompanha a falha vai no texto: a recusa é uma linha só.
fn rejection_text(failed: &[MarkItem], blocked: &[MarkItem], text: String) -> String {
    let text = match failed {
        [] => return text,
        [item] => format!("Item {item} falhou: {text}"),
        items => format!("Itens {} falharam: {text}", listed(items)),
    };
    match blocked {
        [] => text,
        [item] => format!("{text} · item {item} bloqueado"),
        items => format!("{text} · itens {} bloqueados", listed(items)),
    }
}

/// Célula "Marcas" e motivo final da conferência, ou o motivo de não gravar nada.
pub(crate) fn settle(check: MarkCheck) -> std::result::Result<(String, String), String> {
    let MarkCheck {
        marks,
        action,
        origin,
        label,
        items,
        manual,
        text,
    } = check;
    // a linha da máquina não leva palavra nem marca de quem pediu
    if origin == ReviewOrigin::Oraculo {
        return match marks {
            Some(_) => Err(format!(
                "{label}: a conferência é da máquina e não aceita marcas{NOTHING}"
            )),
            None => Ok((String::new(), APPROVED_TEXT.to_string())),
        };
    }
    if action == ReviewAction::Block {
        return manual_block::settle(marks, label, items, text);
    }
    let Some(marks) = marks else {
        let by_person = origin != ReviewOrigin::Autonoma;
        let required = items.required();
        if action == ReviewAction::Accept && by_person && !required.is_empty() {
            return Err(missing_marks(label, items, &required));
        }
        return Ok((String::new(), text));
    };
    if action == ReviewAction::Withdraw {
        return Err(format!("a retirada não aceita marcas{NOTHING}"));
    }
    known_items(marks, label, items)?;
    if action == ReviewAction::Accept {
        acceptable(marks, label, items)?;
        return Ok((marks.cell(), text));
    }
    let (failed, blocked) = (marks.failed(), marks.with(Mark::Blocked));
    if manual && failed.is_empty() && !blocked.is_empty() {
        return Err(format!(
            "{label}: nenhum item falhou; para o caso que não pôde ser testado, use --blocked com as mesmas marcas{NOTHING}"
        ));
    }
    let text = rejection_text(&failed, &blocked, text);
    Ok((marks.cell(), text))
}

#[cfg(test)]
#[path = "evidence_marks_tests.rs"]
mod tests;
