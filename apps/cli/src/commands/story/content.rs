//! Os critérios e as decisões gravados no arquivo da história (SPEC-115, "Arquivo da história").

use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};

use crate::commands::state_block::{indented_end, is_key_line, joined};
use crate::support::yaml_escape;

use super::plan_map::Criterion;
use super::store::{listed, unquoted};

/// De onde veio a decisão do usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    Chat,
    // Construída só pelo servidor do painel, uma feature fora do padrão.
    #[cfg_attr(not(feature = "painel"), allow(dead_code))]
    Painel,
}

impl Origin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Painel => "painel",
        }
    }
}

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
            Origin::Chat.as_str().to_string()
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

/// O texto do usuário numa linha só, sem caracteres de controle: uma quebra dentro dele viraria outra
/// chave do arquivo.
pub(crate) fn plain_words(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = line.chars().filter(|letter| !letter.is_control()).collect();
    kept.trim().to_string()
}

/// O arquivo com a decisão no fim de `decisions`; o resto fica como está.
pub(super) fn appended(content: &str, decision: &Decision) -> String {
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let is_block = |line: &String| is_key_line(line, "decisions");
    let start = lines.iter().position(is_block).unwrap_or_else(|| {
        lines.push(String::new());
        lines.len() - 1
    });
    lines[start] = "decisions:".to_string();
    let end = indented_end(&lines, start);
    lines.splice(end..end, decision_lines(decision));
    joined(&lines)
}

fn decision_lines(decision: &Decision) -> Vec<String> {
    let mut lines = vec![
        format!("  - result: {}", decision.result.as_str()),
        format!("    at: {}", decision.at),
        format!("    version: {}", decision.version),
    ];
    if !decision.origin.is_empty() {
        lines.push(format!("    origin: {}", decision.origin));
    }
    lines.push(format!("    words: \"{}\"", yaml_escape(&decision.words)));
    lines.push(format!("    tasks: [{}]", decision.tasks.join(", ")));
    lines
}
