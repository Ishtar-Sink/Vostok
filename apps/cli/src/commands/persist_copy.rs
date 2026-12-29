//! Cópia das evidências no projeto (`vostok task persist`): os ajustes, as decisões do usuário e o que
//! o guia diz de cada arquivo.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::task::utc_now;

const REVIEWERS: [&str; 2] = ["agente", "usuário"];
/// Revisão que falta: fica no guia para ser preenchida, e a conclusão é recusada enquanto restar.
pub(super) const PENDING_REVIEW: &str = "#{REVISAO}";

pub(super) struct PersistSettings {
    pub dir: String,
    pub readme: String,
    pub max_mb: f64,
}

impl PersistSettings {
    pub(super) fn target(&self, root: &Path, spec: &str, task: &str) -> PathBuf {
        root.join(self.dir.replace("<SPEC>", spec).replace("<TASK>", task))
    }
}

pub(super) struct PersistOptions {
    pub redact: Vec<String>,
    pub exclude: Vec<String>,
    pub accept: Vec<String>,
    pub reviewed: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PersistDecision {
    Redact,
    Exclude,
    Accept,
}

pub(super) enum PersistCopy {
    Text {
        content: String,
        note: Option<&'static str>,
    },
    Binary(Vec<u8>),
    Excluded,
    Large {
        size: u64,
        hash: String,
        origin: String,
    },
}

impl PersistCopy {
    fn is_copied(&self) -> bool {
        matches!(self, Self::Text { .. } | Self::Binary(_))
    }

    /// O que o guia diz ao lado do nome do arquivo; vazio para a cópia sem ressalva.
    pub(super) fn note(&self) -> String {
        match self {
            Self::Text {
                note: Some(note), ..
            } => format!(" ({note})"),
            Self::Excluded => " (não copiado: excluído por decisão do usuário)".to_string(),
            Self::Large { size, hash, origin } => format!(
                " (não copiado: {}, SHA-256 `{hash}`, original em `{origin}`)",
                human_size(*size)
            ),
            _ => String::new(),
        }
    }
}

/// O que o guia precisa saber das cópias: os arquivos, as revisões desta chamada e o guia anterior.
pub(super) struct Copies<'c> {
    pub copies: &'c [(String, PersistCopy)],
    pub reviews: &'c HashMap<&'c str, &'c str>,
    pub previous: &'c str,
}

impl Copies<'_> {
    fn find(&self, name: &str) -> Option<&PersistCopy> {
        let mut copies = self.copies.iter();
        copies
            .find(|(copied, _)| copied == name)
            .map(|(_, copy)| copy)
    }

    pub(super) fn is_copied(&self, name: &str) -> bool {
        self.find(name).is_some_and(PersistCopy::is_copied)
    }

    pub(super) fn note(&self, name: &str) -> String {
        self.find(name).map(PersistCopy::note).unwrap_or_default()
    }

    /// Revisão do arquivo: a desta chamada, a que `previous` traz do guia anterior ou a que falta.
    pub(super) fn review_or(
        &self,
        name: &str,
        previous: impl FnOnce() -> Option<String>,
    ) -> String {
        match self.find(name) {
            Some(PersistCopy::Binary(_)) => match self.reviews.get(name) {
                Some(who) => {
                    let today = &utc_now()[..10];
                    format!("revisado pelo {who} em {today}, sem dado sensível.")
                }
                None => previous().unwrap_or_else(|| PENDING_REVIEW.to_string()),
            },
            Some(PersistCopy::Text { .. }) => {
                "texto conferido automaticamente; caminhos pessoais trocados por `~`.".to_string()
            }
            _ => "não copiado.".to_string(),
        }
    }
}

/// Decisões do usuário por arquivo; um arquivo desconhecido ou com duas decisões é recusado.
pub(super) fn persist_decisions<'a>(
    options: &'a PersistOptions,
    files: &[String],
) -> Result<HashMap<&'a str, PersistDecision>> {
    let mut decisions = HashMap::new();
    for (names, decision) in [
        (&options.redact, PersistDecision::Redact),
        (&options.exclude, PersistDecision::Exclude),
        (&options.accept, PersistDecision::Accept),
    ] {
        for name in names {
            if !files.contains(name) {
                bail!("arquivo '{name}' não está entre as evidências da tarefa");
            }
            if decisions.insert(name.as_str(), decision).is_some() {
                bail!("o arquivo '{name}' tem mais de uma decisão");
            }
        }
    }
    Ok(decisions)
}

/// Revisões de binários (`arquivo=agente` ou `arquivo=usuário`); o nome do arquivo pode ter `=`.
pub(super) fn persist_reviews<'a>(
    reviewed: &'a [String],
    files: &[String],
) -> Result<HashMap<&'a str, &'a str>> {
    let mut reviews = HashMap::new();
    for item in reviewed {
        let Some((name, who)) = item.rsplit_once('=') else {
            bail!("revisão fora do formato: '{item}' (use <arquivo>=<agente|usuário>)");
        };
        if !REVIEWERS.contains(&who) {
            bail!("revisão com revisor inválido: '{who}' (use agente ou usuário)");
        }
        if !files.iter().any(|file| file == name) {
            bail!("arquivo '{name}' não está entre as evidências da tarefa");
        }
        reviews.insert(name, who);
    }
    Ok(reviews)
}

fn human_size(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}
