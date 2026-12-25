//! Publicação da versão mostrada do relato e da sugestão e o link de nova issue (SPEC-114).

use std::path::Path;

use anyhow::Result;
use clap::Args;
use serde_json::json;

use crate::commands::cycle::outcome::{self, Outcome, StopKind};
use crate::commands::issue::facts::IssueKind;
use crate::commands::issue::github::{refuse, GitHub, Method, Refusal};
use crate::harness::Harness;
use crate::support::{frontmatter_get, frontmatter_set};

/// Acima disso o navegador ou o GitHub podem cortar o link.
pub(crate) const MAX_LINK: usize = 8000;
const ANSWER_USER: &str = "responder ao usuário";
const NEXT_NUMBER_CREATED: &str =
    "conferir no repositório se a issue foi criada antes de rodar o comando de novo";

/// Arquivo aceito pelo check: título, corpo sem front-matter nem comentários, versão e tipo da issue.
pub(crate) struct Checked {
    pub title: String,
    pub body: String,
    pub version: String,
    pub kind: IssueKind,
}

/// O que muda entre o relato e a sugestão: comando, substantivo nas mensagens e conferência.
pub(crate) struct ReportKind {
    pub command: &'static str,
    pub subject: &'static str,
    pub object: &'static str,
    pub of: &'static str,
    pub check: fn(&Harness, &str) -> Result<Checked>,
}

/// Argumentos do `publish`, todos opcionais para a falta de um sair com `Próximo:` e código 1, não com o código 2 do clap.
#[derive(Debug, Args)]
pub struct PublishArgs {
    pub file: Option<String>,
    #[arg(long = "versao")]
    pub version: Option<String>,
    #[arg(long = "numero")]
    pub number: Option<u64>,
}

struct Request<'a> {
    file: String,
    version: String,
    number: Option<u64>,
    kind: &'a ReportKind,
}

pub(crate) fn print_link(repository: &str, checked: &Checked, file: &str, kind: &ReportKind) {
    let base = format!(
        "https://github.com/{repository}/issues/new?title={}",
        percent_encode(&checked.title)
    );
    let full = format!("{base}&body={}", percent_encode(&checked.body));
    if full.len() <= MAX_LINK {
        println!("{full}");
    } else {
        println!("{base}");
        println!(
            "{} passa do limite de {MAX_LINK} caracteres do link: abra o link e cole o corpo de {file} na issue.",
            kind.subject
        );
    }
}

pub(crate) fn run(harness: &Harness, args: PublishArgs, kind: &ReportKind) -> Result<()> {
    let file = args.file.clone().unwrap_or_else(|| "<arquivo>".to_string());
    let Err(error) = publish(harness, args, kind) else {
        return Ok(());
    };
    if outcome::exit_status(&error).is_some() {
        return Err(error);
    }
    let next = error.downcast_ref::<Refusal>().map_or_else(
        || {
            format!(
                "corrigir o erro acima, rodar {} check {file} e mostrar de novo",
                kind.command
            )
        },
        |refusal| refusal.next.clone(),
    );
    println!("Próximo: {next}");
    Err(error)
}

fn publish(harness: &Harness, args: PublishArgs, kind: &ReportKind) -> Result<()> {
    let c = kind.command;
    let (Some(file), Some(version)) = (args.file, args.version) else {
        return refuse(
            &format!("rodar {c} check <arquivo> e usar a versão impressa em {c} publish <arquivo> --versao <hash>"),
            format!("Uso: {c} publish <arquivo> --versao <hash> [--numero <N>]"),
        );
    };
    let checked = (kind.check)(harness, &file)?;
    if version != checked.version {
        return Outcome::new(format!(
            "rodar {c} check {file} e mostrar {} de novo",
            kind.object
        ))
        .stopped(
            StopKind::Agent,
            format!("a versão {version} não é a {} atual", kind.of),
        )
        .finish(false);
    }
    if let Some(n) = published_number(&file) {
        return refuse(
            &format!(
                "responder ao usuário que {} já está na issue #{n}",
                kind.object
            ),
            format!("{file} já foi publicado na issue #{n}"),
        );
    }
    let github = GitHub::detect(harness)?;
    let request = Request {
        file,
        version,
        number: args.number,
        kind,
    };
    match request.number {
        Some(number) => register_number(&github, &request, &checked, number),
        None if github.can_write() => create_issue(&github, &request, &checked),
        None => ask_for_number(&github, &request, &checked),
    }
}

fn published_number(file: &str) -> Option<u64> {
    let value = frontmatter_get(Path::new(file), "issue").ok()?;
    value.trim().parse::<u64>().ok()
}

fn next_with_number(request: &Request) -> String {
    format!(
        "{} publish {} --versao {} --numero <N>",
        request.kind.command, request.file, request.version
    )
}

fn register_number(
    github: &GitHub,
    request: &Request,
    checked: &Checked,
    number: u64,
) -> Result<()> {
    let issue = github.issue(number)?;
    if issue.kind != Some(checked.kind) {
        return refuse(
            &format!(
                "conferir o número da issue com o usuário e rodar {}",
                next_with_number(request)
            ),
            format!(
                "a issue #{number} tem o título '{}', que não começa com {}",
                issue.title,
                checked.kind.prefix()
            ),
        );
    }
    frontmatter_set(Path::new(&request.file), "issue", &number.to_string())?;
    println!("Issue registrada: {}", github.issue_url(number));
    Outcome::new(ANSWER_USER).finish(false)
}

fn create_issue(github: &GitHub, request: &Request, checked: &Checked) -> Result<()> {
    let body = json!({ "title": checked.title, "body": checked.body });
    let response = github.send(Method::Post, &github.endpoint("issues"), &body)?;
    let Some(number) = response.json["number"].as_u64() else {
        return refuse(
            NEXT_NUMBER_CREATED,
            "o GitHub não devolveu o número da issue criada",
        );
    };
    let url = response.json["html_url"]
        .as_str()
        .map_or_else(|| github.issue_url(number), str::to_string);
    if let Err(error) = frontmatter_set(Path::new(&request.file), "issue", &number.to_string()) {
        return refuse(
            &format!(
                "rodar {} publish {} --versao {} --numero {number}",
                request.kind.command, request.file, request.version
            ),
            format!(
                "a issue #{number} foi criada, mas o número não foi gravado em {}: {error}",
                request.file
            ),
        );
    }
    println!("Issue criada: {url}");
    Outcome::new(ANSWER_USER).finish(false)
}

fn ask_for_number(github: &GitHub, request: &Request, checked: &Checked) -> Result<()> {
    print_link(github.repository(), checked, &request.file, request.kind);
    Outcome::new(format!(
        "perguntar ao usuário o número da issue e rodar {}",
        next_with_number(request)
    ))
    .stopped(StopKind::User, "crie a issue pelo link e informe o número")
    .finish(false)
}

/// Percent-encoding de URL: só os caracteres não reservados ficam como estão.
pub(crate) fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
