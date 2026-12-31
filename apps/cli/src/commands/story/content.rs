//! Os critérios e as decisões gravados no arquivo da história (SPEC-115, "Arquivo da história").

use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};

use super::plan_map::Criterion;
use super::store::{listed, unquoted};

const DEFAULT_ORIGIN: &str = "chat";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecisionResult {
    Accepted,
    Rejected,
    /// O aceite anulado porque uma tarefa da história foi reaberta.
    Voided,
}

impl DecisionResult {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Voided => "voided",
        }
    }

    fn parse(text: &str) -> Result<Self> {
        [Self::Accepted, Self::Rejected, Self::Voided]
            .into_iter()
            .find(|result| result.as_str() == text)
            .ok_or_else(|| anyhow!("decisão \"{text}\" desconhecida"))
    }
}

/// O que foi decidido sobre a história, na ordem do arquivo.
#[derive(Debug, Clone)]
pub(crate) struct Decision {
    pub(crate) result: DecisionResult,
    pub(crate) at: String,
    pub(crate) version: String,
    /// `chat` ou `painel`; vazia no aceite anulado, que ninguém decidiu.
    pub(crate) origin: String,
    pub(crate) words: String,
    pub(crate) tasks: Vec<String>,
}

type Item<'a> = HashMap<&'a str, &'a str>;

/// Os itens de um bloco do começo da linha, cada um com as chaves e os valores como estão no arquivo.
fn items<'a>(content: &'a str, block: &str) -> Result<Vec<Item<'a>>> {
    let start = format!("{block}:");
    let mut lines = content.lines().skip_while(|line| !line.starts_with(&start));
    if lines.next().is_none() {
        bail!("falta \"{block}\"");
    }
    let mut items: Vec<Item> = Vec::new();
    for line in lines.take_while(|line| line.is_empty() || line.starts_with(' ')) {
        let field = match line.strip_prefix("  - ") {
            Some(first) => {
                items.push(Item::new());
                first
            }
            None => line,
        };
        if let (Some(item), Some((key, value))) = (items.last_mut(), field.split_once(':')) {
            item.insert(key.trim(), value.trim());
        }
    }
    Ok(items)
}

pub(super) fn criteria(content: &str, story: &str) -> Result<Vec<Criterion>> {
    let criterion = |item: &Item| {
        let field = |key: &str| {
            let value = item.get(key).copied();
            value.ok_or_else(|| anyhow!("critério sem \"{key}\""))
        };
        Ok(Criterion {
            story: story.to_string(),
            given: unquoted(field("given")?),
            when: unquoted(field("when")?),
            then: unquoted(field("then")?),
            tests: listed(field("tests")?),
        })
    };
    items(content, "criteria")?.iter().map(criterion).collect()
}

pub(super) fn decisions(content: &str) -> Result<Vec<Decision>> {
    items(content, "decisions")?.iter().map(decision).collect()
}

fn decision(item: &Item) -> Result<Decision> {
    let field = |key: &str| item.get(key).copied().unwrap_or_default();
    let Some(result) = item.get("result") else {
        bail!("decisão sem \"result\"");
    };
    let result = DecisionResult::parse(result)?;
    let origin = match (unquoted(field("origin")), result) {
        (origin, DecisionResult::Accepted | DecisionResult::Rejected) if origin.is_empty() => {
            DEFAULT_ORIGIN.to_string()
        }
        (origin, _) => origin,
    };
    Ok(Decision {
        result,
        at: unquoted(field("at")),
        version: unquoted(field("version")),
        origin,
        words: unquoted(field("words")),
        tasks: listed(field("tasks")),
    })
}
