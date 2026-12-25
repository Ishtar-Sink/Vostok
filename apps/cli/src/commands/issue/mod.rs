//! Comandos issue: correções respondidas, estado e comentário das issues do harness (SPEC-114).

pub mod facts;
pub mod github;

use anyhow::Result;
use clap::Subcommand;
use serde_json::{json, Value};

use crate::commands::cycle::outcome::{self, Exit, Outcome, StopKind};
use crate::harness::Harness;
use crate::support::sha256_hex;
use facts::{collect, IssueFacts, IssueKind};
use github::{refuse, GitHub, Issue, Method, Refusal};

const VERSION_LENGTH: usize = 12;
const FALLBACK_NEXT: &str = "corrigir o erro acima e rodar o comando de novo";
const ANSWER_USER: &str = "responder ao usuário";
const ERROR_CODE: u8 = 1;

#[derive(Debug, Subcommand)]
pub enum IssueCommand {
    /// Lista as suas issues de defeito do harness com a correção respondida.
    Fixes {
        #[arg(long)]
        json: bool,
    },
    /// Mostra o estado de uma issue do harness: tipo, resposta, versão citada, release e specs ligadas.
    Status {
        numero: u64,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o comentário com a versão e, com a versão mostrada, publica o comentário na issue.
    Comment {
        numero: u64,
        #[arg(long)]
        arquivo: String,
        #[arg(long)]
        versao: Option<String>,
        #[arg(long)]
        fechar: bool,
    },
}

pub fn run(command: IssueCommand) -> Result<()> {
    let json = matches!(
        command,
        IssueCommand::Fixes { json: true } | IssueCommand::Status { json: true, .. }
    );
    let Err(error) = execute(command) else {
        return Ok(());
    };
    if outcome::exit_status(&error).is_some() {
        return Err(error);
    }
    let next = error
        .downcast_ref::<Refusal>()
        .map_or(FALLBACK_NEXT, |refusal| refusal.next.as_str());
    if json {
        let value = json!({ "parar": null, "proximo": next, "codigo": ERROR_CODE });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!("Próximo: {next}");
    }
    Err(error)
}

fn execute(command: IssueCommand) -> Result<()> {
    match command {
        IssueCommand::Fixes { json } => fixes(json),
        IssueCommand::Status { numero, json } => status(numero, json),
        IssueCommand::Comment {
            numero,
            arquivo,
            versao,
            fechar,
        } => comment(numero, &arquivo, versao.as_deref(), fechar),
    }
}

fn finish(outcome: Outcome, json: Option<(&str, Value)>) -> Result<()> {
    let Some((key, data)) = json else {
        return outcome.finish(false);
    };
    let mut value = outcome.json();
    value[key] = data;
    println!("{}", serde_json::to_string_pretty(&value)?);
    match outcome.code() {
        0 => Ok(()),
        code => Err(anyhow::Error::new(Exit(code))),
    }
}

fn print_lines(lines: &[String]) {
    for line in lines {
        println!("{line}");
    }
}

fn fixes(json: bool) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let github = GitHub::detect(&harness)?;
    if !github.can_write() {
        let outcome =
            Outcome::new("perguntar ao usuário o número da issue e rodar vostok issue status <N>")
                .stopped(
                    StopKind::User,
                    "sem o gh autenticado, a CLI não sabe quais issues são suas",
                );
        return finish(outcome, json.then(|| ("issues", json!([]))));
    }
    let answered = answered_bugs(&github, &harness)?;
    let (lines, outcome) = fixes_summary(&answered);
    if json {
        let issues: Vec<Value> = answered.iter().map(IssueFacts::json).collect();
        return finish(outcome, Some(("issues", Value::from(issues))));
    }
    print_lines(&lines);
    finish(outcome, None)
}

fn answered_bugs(github: &GitHub, harness: &Harness) -> Result<Vec<IssueFacts>> {
    let mut answered = Vec::new();
    for issue in github.my_open_issues()? {
        if issue.kind != Some(IssueKind::Bug) {
            continue;
        }
        let facts = collect(github, harness, issue)?;
        if facts.answer.is_some() {
            answered.push(facts);
        }
    }
    Ok(answered)
}

fn fixes_summary(answered: &[IssueFacts]) -> (Vec<String>, Outcome) {
    match answered {
        [] => (
            Vec::new(),
            Outcome::new(ANSWER_USER)
                .stopped(StopKind::User, "nenhuma issue de defeito respondida"),
        ),
        [only] => (only.lines(), only.next()),
        many => {
            let lines = many
                .iter()
                .map(|facts| {
                    let version = facts.version.as_deref().unwrap_or("-");
                    format!(
                        "#{} {} (versão {version})",
                        facts.issue.number, facts.issue.title
                    )
                })
                .collect();
            let outcome = Outcome::new(
                "perguntar ao usuário qual issue validar e rodar vostok issue status <N>",
            )
            .stopped(
                StopKind::User,
                format!("{} issues de defeito respondidas", many.len()),
            );
            (lines, outcome)
        }
    }
}

/// Lê a issue e recusa a que não tem um dos prefixos do harness.
fn harness_issue(github: &GitHub, number: u64) -> Result<Issue> {
    let issue = github.issue(number)?;
    if issue.kind.is_none() {
        let prefixes: Vec<&str> = IssueKind::ALL.iter().map(|kind| kind.prefix()).collect();
        return refuse(
            &format!("responder ao usuário que a issue #{number} não é do harness"),
            format!(
                "a issue #{number} não é do harness: o título '{}' não começa com {}, {} nem {}",
                issue.title, prefixes[0], prefixes[1], prefixes[2]
            ),
        );
    }
    Ok(issue)
}

fn status(number: u64, json: bool) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let github = GitHub::detect(&harness)?;
    let issue = harness_issue(&github, number)?;
    let facts = collect(&github, &harness, issue)?;
    if json {
        return finish(facts.next(), Some(("issue", facts.json())));
    }
    print_lines(&facts.lines());
    finish(facts.next(), None)
}

fn print_text(text: &str) {
    print!("{text}");
    if !text.ends_with('\n') {
        println!();
    }
}

fn comment(number: u64, file: &str, version: Option<&str>, close: bool) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    let github = GitHub::detect(&harness)?;
    let Ok(text) = std::fs::read_to_string(file) else {
        return refuse(
            &format!("gravar o comentário em {file} e rodar o comando de novo"),
            format!("comentário não encontrado: {file}"),
        );
    };
    let mut current = sha256_hex(text.as_bytes());
    current.truncate(VERSION_LENGTH);
    harness_issue(&github, number)?;
    let shown = format!("vostok issue comment {number} --arquivo {file}");
    let Some(version) = version else {
        print_text(&text);
        println!("Versão: {current}");
        let close_flag = if close { " --fechar" } else { "" };
        let outcome = Outcome::new(format!("{shown} --versao {current}{close_flag}")).stopped(
            StopKind::User,
            "mostre o comentário ao usuário e peça a autorização",
        );
        return outcome.finish(false);
    };
    if version != current {
        let reason = format!("a versão {version} não é a do comentário atual");
        return Outcome::new(shown)
            .stopped(StopKind::Agent, reason)
            .finish(false);
    }
    if !github.can_write() {
        return paste_by_link(&github, number, &text, close);
    }
    publish(&github, number, &text, close)
}

fn paste_by_link(github: &GitHub, number: u64, text: &str, close: bool) -> Result<()> {
    print_text(text);
    println!("Link: {}", github.issue_url(number));
    let close_hint = if close { " e feche a issue" } else { "" };
    let reason = format!("sem o gh autenticado, cole o comentário na issue pelo link{close_hint}");
    Outcome::new(ANSWER_USER)
        .stopped(StopKind::User, reason)
        .finish(false)
}

fn publish(github: &GitHub, number: u64, text: &str, close: bool) -> Result<()> {
    let endpoint = github.endpoint(&format!("issues/{number}/comments"));
    let response = github.send(Method::Post, &endpoint, &json!({ "body": text }))?;
    let url = response.json["html_url"].as_str().unwrap_or_default();
    println!("Comentário publicado: {url}");
    if close {
        let endpoint = github.endpoint(&format!("issues/{number}"));
        github.send(Method::Patch, &endpoint, &json!({ "state": "closed" }))?;
        println!("Issue fechada: #{number}");
    }
    Outcome::new(ANSWER_USER).finish(false)
}
