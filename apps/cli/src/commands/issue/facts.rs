//! Fatos de uma issue do harness: tipo pelo prefixo, resposta, versão citada e specs ligadas (SPEC-114).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::json;

use super::github::{GitHub, Issue};
use crate::commands::cycle::outcome::{Outcome, StopKind};
use crate::commands::release_version::ReleaseVersion;
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

const NO_ANSWER_NEXT: &str = "responder ao usuário";
const RELEASE_NEXT: &str = "responder ao usuário que a validação fica para depois da release";
const SPEC_FILE: &str = "spec.md";
const TEST_SUFFIXES: [&str; 3] = ["-alpha", "-beta", "-rc"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    Bug,
    Improvement,
    Feature,
}

impl IssueKind {
    pub const ALL: [IssueKind; 3] = [IssueKind::Bug, IssueKind::Improvement, IssueKind::Feature];

    pub fn from_title(title: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| {
            title
                .strip_prefix(kind.prefix())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        })
    }

    pub fn prefix(self) -> &'static str {
        match self {
            IssueKind::Bug => "[harness-bug]",
            IssueKind::Improvement => "[harness-improvement]",
            IssueKind::Feature => "[harness-feature]",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            IssueKind::Bug => "bug",
            IssueKind::Improvement => "improvement",
            IssueKind::Feature => "feature",
        }
    }

    pub fn marker(self) -> &'static str {
        match self {
            IssueKind::Bug => "<!-- vostok:fix -->",
            IssueKind::Improvement | IssueKind::Feature => "<!-- vostok:release -->",
        }
    }
}

pub fn answer(kind: IssueKind, comments: &[String]) -> Option<&str> {
    comments
        .iter()
        .rev()
        .find(|comment| comment.contains(kind.marker()))
        .map(String::as_str)
}

/// Primeiro `X.Y.Z` do texto, com o sufixo da versão de teste quando houver.
pub fn cited_version(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == 'v'))
        .map(|piece| piece.trim_matches('.'))
        .map(|piece| piece.strip_prefix('v').unwrap_or(piece))
        .find(|piece| ReleaseVersion::parse(piece).is_some())
        .map(|version| format!("{version}{}", test_suffix(after(text, version))))
}

/// O que vem depois da primeira ocorrência de `version` em `text`.
fn after<'a>(text: &'a str, version: &str) -> &'a str {
    text.split_once(version).map_or("", |(_, rest)| rest)
}

/// Sufixo de versão de teste no começo de `rest`, como `-beta.1`; vazio sem ele. Outro texto depois do
/// hífen, como a plataforma no nome de um pacote, não faz parte da versão.
fn test_suffix(rest: &str) -> &str {
    let Some(name) = TEST_SUFFIXES.iter().find(|name| rest.starts_with(**name)) else {
        return "";
    };
    let tail = &rest[name.len()..];
    if tail.starts_with(|c: char| c.is_alphanumeric()) {
        return "";
    }
    let digits = tail.strip_prefix('.').map_or(0, |number| {
        number.chars().take_while(char::is_ascii_digit).count()
    });
    let dot = usize::from(digits > 0);
    &rest[..name.len() + dot + digits]
}

pub fn is_older(installed: &str, cited: &str) -> Option<bool> {
    Some(ReleaseVersion::parse(installed)? < ReleaseVersion::parse(cited)?)
}

pub fn linked_specs(harness: &Harness, number: u64) -> Result<Vec<String>> {
    let wanted = number.to_string();
    let ids: BTreeSet<String> = spec_files(harness)?
        .iter()
        .filter(|path| frontmatter_get(path, "issue").is_ok_and(|value| value == wanted))
        .filter_map(|path| frontmatter_get(path, "id").ok())
        .filter(|id| !id.is_empty())
        .collect();
    Ok(ids.into_iter().collect())
}

fn spec_files(harness: &Harness) -> Result<Vec<PathBuf>> {
    let specs = harness.path("specs")?;
    let config = harness.config_file("specs.yml");
    let mut files = Vec::new();
    for key in ["draft_dir", "refined_dir"] {
        let folder = specs.join(config_get(&config, key)?);
        files.extend(
            entries(&folder).filter(|path| path.extension().is_some_and(|ext| ext == "md")),
        );
    }
    let archive = harness.path("archive")?;
    files.extend(
        entries(&archive)
            .map(|folder| folder.join(SPEC_FILE))
            .filter(|path| path.is_file()),
    );
    Ok(files)
}

/// Entradas diretas da pasta; pasta ausente conta como vazia.
fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

pub struct IssueFacts {
    pub issue: Issue,
    pub answer: Option<String>,
    pub version: Option<String>,
    pub published: Option<bool>,
    pub installed: String,
    pub older: Option<bool>,
    pub specs: Vec<String>,
}

pub fn collect(github: &GitHub, harness: &Harness, issue: Issue) -> Result<IssueFacts> {
    let comments = github.comments(issue.number)?;
    let answer = issue
        .kind
        .and_then(|kind| answer(kind, &comments))
        .map(str::to_string);
    let version = answer.as_deref().and_then(cited_version);
    let published = match &version {
        Some(version) => Some(github.release_published(version)?),
        None => None,
    };
    let installed = crate::manifest::VERSION.to_string();
    let older = version
        .as_deref()
        .and_then(|cited| is_older(&installed, cited));
    let specs = linked_specs(harness, issue.number)?;
    Ok(IssueFacts {
        issue,
        answer,
        version,
        published,
        installed,
        older,
        specs,
    })
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "sim"
    } else {
        "não"
    }
}

impl IssueFacts {
    pub fn lines(&self) -> Vec<String> {
        let kind = self.issue.kind.map(IssueKind::name).unwrap_or("-");
        let specs = if self.specs.is_empty() {
            "nenhuma".to_string()
        } else {
            self.specs.join(", ")
        };
        let mut lines = vec![
            format!("Issue #{}: {}", self.issue.number, self.issue.title),
            format!("Tipo: {kind}"),
            format!("Estado: {}", self.issue.state),
            format!("Resposta da correção: {}", yes_no(self.answer.is_some())),
            format!("Versão citada: {}", self.version.as_deref().unwrap_or("-")),
            format!(
                "Release publicada: {}",
                self.published.map(yes_no).unwrap_or("-")
            ),
            format!("Versão instalada: {}", self.installed),
            format!("Specs ligadas: {specs}"),
            format!("Link: {}", self.issue.url),
        ];
        if let Some(answer) = &self.answer {
            lines.push("Resposta:".to_string());
            lines.extend(answer.lines().map(str::to_string));
        }
        lines
    }

    pub fn json(&self) -> serde_json::Value {
        json!({
            "numero": self.issue.number,
            "titulo": self.issue.title,
            "tipo": self.issue.kind.map(IssueKind::name),
            "estado": self.issue.state,
            "link": self.issue.url,
            "tem_resposta": self.answer.is_some(),
            "resposta": self.answer,
            "versao_citada": self.version,
            "release_publicada": self.published,
            "versao_instalada": self.installed,
            "instalada_mais_antiga": self.older,
            "specs": self.specs,
        })
    }

    pub fn next(&self) -> Outcome {
        if let (Some(version), Some(false)) = (&self.version, self.published) {
            return Outcome::new(RELEASE_NEXT).stopped(
                StopKind::User,
                format!("a release v{version} ainda não foi publicada"),
            );
        }
        if self.answer.is_none() {
            return Outcome::new(NO_ANSWER_NEXT);
        }
        match (self.older, &self.version) {
            (Some(true), Some(version)) => Outcome::new(format!(
                "reinstalar o vostok {version} pelos passos da resposta e rodar vostok update"
            )),
            _ => Outcome::new("rodar vostok update e seguir os passos da resposta"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_comes_from_the_title_prefix() {
        assert_eq!(
            IssueKind::from_title("[harness-bug] Trava"),
            Some(IssueKind::Bug)
        );
        assert_eq!(
            IssueKind::from_title("[harness-improvement] Melhor"),
            Some(IssueKind::Improvement)
        );
        assert_eq!(
            IssueKind::from_title("[harness-feature]"),
            Some(IssueKind::Feature)
        );
        assert_eq!(IssueKind::from_title("Trava sem prefixo"), None);
        assert_eq!(IssueKind::from_title("[harness-bugx] Trava"), None);
    }

    #[test]
    fn answer_is_the_last_comment_with_the_marker_of_the_kind() {
        let comments = vec![
            "<!-- vostok:fix -->\nprimeira".to_string(),
            "sem marcador".to_string(),
            "<!-- vostok:fix -->\nsegunda".to_string(),
            "<!-- vostok:release -->\nrelease".to_string(),
        ];
        assert_eq!(
            answer(IssueKind::Bug, &comments),
            Some("<!-- vostok:fix -->\nsegunda")
        );
        let release_only = vec!["<!-- vostok:release -->\nrelease".to_string()];
        assert_eq!(answer(IssueKind::Bug, &release_only), None);
        assert_eq!(
            answer(IssueKind::Feature, &release_only),
            Some("<!-- vostok:release -->\nrelease")
        );
    }

    #[test]
    fn cited_version_is_the_first_x_y_z() {
        assert_eq!(
            cited_version("Corrigido na versão 0.19.0 (SPEC-114)."),
            Some("0.19.0".to_string())
        );
        assert_eq!(cited_version("Saiu na v1.2.3."), Some("1.2.3".to_string()));
        assert_eq!(cited_version("SPEC-114"), None);
        assert_eq!(cited_version("versão 1.2"), None);
    }

    #[test]
    fn older_compares_each_part_as_a_number() {
        assert_eq!(is_older("0.9.0", "0.10.0"), Some(true));
        assert_eq!(is_older("0.10.0", "0.9.0"), Some(false));
        assert_eq!(is_older("1.2.3", "1.2.3"), Some(false));
        assert_eq!(is_older("1.2", "1.2.3"), None);
        assert_eq!(is_older("1.2.3", "a.b.c"), None);
    }

    #[test]
    fn cited_beta_keeps_the_suffix() {
        let cited = |text: &str| cited_version(text).unwrap_or_default();
        assert_eq!(
            cited("Incluído na versão 1.0.0-beta.1 (SPEC-116)."),
            "1.0.0-beta.1"
        );
        assert_eq!(cited("Saiu na v1.0.0-rc."), "1.0.0-rc");
        assert_eq!(cited("Saiu na v1.0.0-beta.12."), "1.0.0-beta.12");
        assert_eq!(cited("vostok-0.19.0-x86_64-apple-darwin"), "0.19.0");
        assert_eq!(cited("a 1.0.0-betania"), "1.0.0");
    }

    #[test]
    fn older_beta_is_before_the_stable_version() {
        assert_eq!(is_older("1.0.0-beta.1", "1.0.0"), Some(true));
        assert_eq!(is_older("1.0.0", "1.0.0-beta.1"), Some(false));
        assert_eq!(is_older("0.21.0", "1.0.0-beta.1"), Some(true));
    }
}
