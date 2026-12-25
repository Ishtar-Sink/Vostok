//! Comandos `bug`: relato de defeito do próprio harness, validado e transformado em link de nova
//! issue no repositório de `harness.repository` (SPEC-008).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};
use clap::Subcommand;

use crate::commands::issue::facts::IssueKind;
use crate::commands::personal_data;
use crate::commands::report_new::{self, NewReport};
use crate::commands::report_publish::{self, print_link, Checked, PublishArgs, ReportKind};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get, frontmatter_lines, template_leftovers};

const CHECK_USAGE: &str = "Uso: vostok bug check <arquivo>";
const LINK_USAGE: &str = "Uso: vostok bug link <arquivo>";
const NEW_USAGE: &str = "Uso: vostok bug new \"<resumo>\"";
const TEMPLATE: &str = "bug/report.md";
const TITLE_PREFIX: &str = "[harness-bug]";
const FRONTMATTER_KEYS: [&str; 3] = ["issue", "title", "created_at"];
const COMMAND: &str = "vostok bug";
const KIND: ReportKind = ReportKind {
    command: COMMAND,
    subject: "O relato",
    object: "o relato",
    of: "do relato",
    check,
};

#[derive(Debug, Subcommand)]
pub enum BugCommand {
    /// Cria o relato já preenchido com o que o sistema informa.
    New { summary: Option<String> },
    /// Valida um relato de defeito do harness, sem alterar nada.
    Check { file: Option<String> },
    /// Imprime o link de nova issue com o título e o corpo do relato.
    Link { file: Option<String> },
    /// Publica a versão mostrada do relato: cria a issue pelo gh ou imprime o link e grava o número.
    Publish(PublishArgs),
}

pub fn run(command: BugCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        BugCommand::New { summary } => {
            let summary = summary.ok_or_else(|| anyhow::Error::msg(NEW_USAGE))?;
            create(&harness, &summary)
        }
        BugCommand::Check { file } => {
            let file = file.ok_or_else(|| anyhow::Error::msg(CHECK_USAGE))?;
            let report = check(&harness, &file)?;
            println!("Relato válido: {file}");
            report_new::finish_accepted(&report.version, "mostrar o relato e pedir a autorização")
        }
        BugCommand::Link { file } => {
            let file = file.ok_or_else(|| anyhow::Error::msg(LINK_USAGE))?;
            let checked = check(&harness, &file)?;
            let repository = config_get(&harness.config_file("main.yml"), "harness.repository")?;
            print_link(&repository, &checked, &file, &KIND);
            Ok(())
        }
        BugCommand::Publish(args) => report_publish::run(&harness, args, &KIND),
    }
}

fn create(harness: &Harness, summary: &str) -> Result<()> {
    let spec = NewReport {
        dir: harness.path("bugs")?,
        template: TEMPLATE,
        title_key: "BUG_TITLE",
        version_key: "BUG_VERSION",
        check_command: "vostok bug check",
        stop_reason: "o relato precisa ser preenchido",
    };
    report_new::create(harness, &spec, summary)
}

fn check(harness: &Harness, file: &str) -> Result<Checked> {
    let path = Path::new(file);
    let Ok(content) = fs::read_to_string(path) else {
        bail!("relato não encontrado: {file}");
    };
    personal_data::ensure_clean(&content, file, "vostok bug check")?;
    let mut problems = Vec::new();
    match frontmatter_lines(&content) {
        None => problems.push("relato sem front-matter".to_string()),
        Some(lines) => {
            for key in FRONTMATTER_KEYS {
                if !lines
                    .iter()
                    .any(|line| line.starts_with(&format!("{key}:")))
                {
                    problems.push(format!("front-matter sem a chave '{key}'"));
                }
            }
        }
    }
    let title = frontmatter_get(path, "title").unwrap_or_default();
    let has_title = title
        .strip_prefix(TITLE_PREFIX)
        .is_some_and(|rest| !rest.trim().is_empty());
    if !has_title {
        problems.push(format!(
            "título precisa começar com '{TITLE_PREFIX}' e ter um resumo: '{title}'"
        ));
    }

    let body = without_comments(body_of(&content));
    let template = fs::read_to_string(harness.path("templates")?.join(TEMPLATE))?;
    for heading in template.lines().filter(|line| line.starts_with("## ")) {
        match section(&body, heading) {
            None => problems.push(format!("seção ausente: {heading}")),
            Some(text) if text.trim().is_empty() => {
                problems.push(format!("seção vazia: {heading}"));
            }
            Some(_) => {}
        }
    }
    for (line, text) in template_leftovers(&content) {
        problems.push(format!("variável sem preencher: linha {line}: {text}"));
    }
    if !problems.is_empty() {
        bail!(
            "o relato {file} tem problemas; nada foi alterado:\n- {}",
            problems.join("\n- ")
        );
    }
    Ok(Checked {
        title,
        body: body.trim().to_string(),
        version: report_new::content_version(&content),
        kind: IssueKind::Bug,
    })
}

/// Conteúdo depois do front-matter.
pub(crate) fn body_of(content: &str) -> &str {
    content
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n").map(|end| &rest[end + 5..]))
        .unwrap_or(content)
}

pub(crate) fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        match rest[start..].find("-->") {
            Some(end) => rest = &rest[start + end + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Texto da seção `heading` até a próxima seção `## `.
pub(crate) fn section<'a>(body: &'a str, heading: &str) -> Option<&'a str> {
    let start = body
        .match_indices(heading)
        .find(|(index, _)| {
            (*index == 0 || body[..*index].ends_with('\n'))
                && body[index + heading.len()..].starts_with(['\n', '\r'])
        })
        .map(|(index, _)| index + heading.len())?;
    let rest = &body[start..];
    let end = rest.find("\n## ").map_or(rest.len(), |end| end + 1);
    Some(&rest[..end])
}
