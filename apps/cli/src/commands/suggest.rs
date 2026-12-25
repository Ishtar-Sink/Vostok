//! Comandos `suggest`: sugestão de melhoria ou de recurso do próprio harness, validada e
//! transformada em link de nova issue no repositório de `harness.repository` (SPEC-014).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};
use clap::Subcommand;

use crate::commands::bug::{body_of, section, without_comments};
use crate::commands::issue::facts::IssueKind;
use crate::commands::personal_data;
use crate::commands::report_new::{self, NewReport};
use crate::commands::report_publish::{self, print_link, Checked, PublishArgs, ReportKind};
use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get, frontmatter_lines, template_leftovers};

const CHECK_USAGE: &str = "Uso: vostok suggest check <arquivo>";
const LINK_USAGE: &str = "Uso: vostok suggest link <arquivo>";
const NEW_USAGE: &str = "Uso: vostok suggest new --tipo <improvement|feature> \"<resumo>\"";
const SUGGESTIONS_DIR: &str = "./work/suggestions";
const FRONTMATTER_KEYS: [&str; 4] = ["type", "issue", "title", "created_at"];
const COMMAND: &str = "vostok suggest";
const KIND: ReportKind = ReportKind {
    command: COMMAND,
    subject: "A sugestão",
    object: "a sugestão",
    of: "da sugestão",
    check,
};
/// Tipos aceitos e o prefixo do título de cada um.
const KINDS: [(&str, &str); 2] = [
    ("improvement", "[harness-improvement]"),
    ("feature", "[harness-feature]"),
];

#[derive(Debug, Subcommand)]
pub enum SuggestCommand {
    /// Cria a sugestão já preenchida com o que o sistema informa.
    New {
        #[arg(long = "tipo")]
        kind: Option<String>,
        summary: Option<String>,
    },
    /// Valida uma sugestão de melhoria ou de recurso do harness, sem alterar nada.
    Check { file: Option<String> },
    /// Imprime o link de nova issue com o título e o corpo da sugestão.
    Link { file: Option<String> },
    /// Publica a versão mostrada da sugestão: cria a issue pelo gh ou imprime o link e grava o número.
    Publish(PublishArgs),
}

pub fn run(command: SuggestCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        SuggestCommand::New { kind, summary } => {
            let (Some(kind), Some(summary)) = (kind, summary) else {
                bail!(NEW_USAGE);
            };
            create(&harness, &kind, &summary)
        }
        SuggestCommand::Check { file } => {
            let file = file.ok_or_else(|| anyhow::Error::msg(CHECK_USAGE))?;
            let suggestion = check(&harness, &file)?;
            println!("Sugestão válida: {file}");
            report_new::finish_accepted(
                &suggestion.version,
                "mostrar a sugestão e pedir a autorização",
            )
        }
        SuggestCommand::Link { file } => {
            let file = file.ok_or_else(|| anyhow::Error::msg(LINK_USAGE))?;
            let checked = check(&harness, &file)?;
            let repository = config_get(&harness.config_file("main.yml"), "harness.repository")?;
            print_link(&repository, &checked, &file, &KIND);
            Ok(())
        }
        SuggestCommand::Publish(args) => report_publish::run(&harness, args, &KIND),
    }
}

fn create(harness: &Harness, kind: &str, summary: &str) -> Result<()> {
    if !KINDS.iter().any(|(name, _)| *name == kind) {
        bail!(invalid_kind(kind));
    }
    let template = format!("suggestion/{kind}.md");
    let spec = NewReport {
        dir: harness.resolve(SUGGESTIONS_DIR),
        template: &template,
        title_key: "SUGGESTION_TITLE",
        version_key: "SUGGESTION_VERSION",
        check_command: "vostok suggest check",
        stop_reason: "a sugestão precisa ser preenchida",
    };
    report_new::create(harness, &spec, summary)
}

fn invalid_kind(kind: &str) -> String {
    format!("tipo inválido '{kind}': use 'improvement' ou 'feature'")
}

fn check(harness: &Harness, file: &str) -> Result<Checked> {
    let path = Path::new(file);
    let Ok(content) = fs::read_to_string(path) else {
        bail!("sugestão não encontrada: {file}");
    };
    personal_data::ensure_clean(&content, file, "vostok suggest check")?;
    let mut problems = Vec::new();
    match frontmatter_lines(&content) {
        None => problems.push("sugestão sem front-matter".to_string()),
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
    let type_name = frontmatter_get(path, "type").unwrap_or_default();
    let body = without_comments(body_of(&content));
    match KINDS.iter().find(|(name, _)| *name == type_name) {
        None => {
            problems.push(invalid_kind(&type_name));
        }
        Some((name, prefix)) => {
            let has_title = title
                .strip_prefix(prefix)
                .is_some_and(|rest| !rest.trim().is_empty());
            if !has_title {
                problems.push(format!(
                    "título precisa começar com '{prefix}' e ter um resumo: '{title}'"
                ));
            }
            let template = fs::read_to_string(
                harness
                    .path("templates")?
                    .join(format!("suggestion/{name}.md")),
            )?;
            for heading in template.lines().filter(|line| line.starts_with("## ")) {
                match section(&body, heading) {
                    None => problems.push(format!("seção ausente: {heading}")),
                    Some(text) if text.trim().is_empty() => {
                        problems.push(format!("seção vazia: {heading}"));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    for (line, text) in template_leftovers(&content) {
        problems.push(format!("variável sem preencher: linha {line}: {text}"));
    }
    if !problems.is_empty() {
        bail!(
            "a sugestão {file} tem problemas; nada foi alterado:\n- {}",
            problems.join("\n- ")
        );
    }
    let kind = IssueKind::ALL
        .into_iter()
        .find(|candidate| candidate.name() == type_name)
        .ok_or_else(|| anyhow::anyhow!(invalid_kind(&type_name)))?;
    Ok(Checked {
        title,
        body: body.trim().to_string(),
        version: report_new::content_version(&content),
        kind,
    })
}
