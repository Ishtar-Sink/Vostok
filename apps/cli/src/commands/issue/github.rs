//! Acesso ao GitHub do harness pelo gh autenticado ou, só para leitura, pela API pública com curl (SPEC-114).

use std::fmt;
use std::io::Write;
use std::process::{Command, Output, Stdio};

use anyhow::{anyhow, bail, Result};
use serde_json::Value;

use super::facts::IssueKind;
use crate::harness::Harness;
use crate::support::config_get;

const API: &str = "https://api.github.com/";
const NOT_FOUND: u16 = 404;
const FORBIDDEN: u16 = 403;
const TOO_MANY_REQUESTS: u16 = 429;
const NEXT_RATE_LIMIT: &str =
    "esperar o limite de requisições ou autenticar o gh com gh auth login e rodar o comando de novo";
const NEXT_REPOSITORY: &str =
    "corrigir harness.repository em config/main.yml para dono/nome e rodar o comando de novo";
const NEXT_INSTALL: &str =
    "instalar o gh (e rodar gh auth login) ou o curl e rodar o comando de novo";
const NEXT_WRITE: &str = "conferir a permissão do gh no repositório e rodar o comando de novo";
const NEXT_NUMBER: &str = "conferir o número da issue com o usuário e rodar o comando de novo";

/// Método das escritas, que só seguem pelo `gh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Post,
    Patch,
}

impl Method {
    fn text(self) -> &'static str {
        match self {
            Method::Post => "POST",
            Method::Patch => "PATCH",
        }
    }
}

pub struct Response {
    pub status: u16,
    pub json: Value,
}

impl Response {
    fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn message(&self) -> &str {
        self.json["message"].as_str().unwrap_or("sem mensagem")
    }
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub body: String,
    pub url: String,
    pub kind: Option<IssueKind>,
}

impl Issue {
    fn from_json(json: &Value) -> Result<Self> {
        let number = json["number"]
            .as_u64()
            .ok_or_else(|| anyhow!("a resposta do GitHub não trouxe o número da issue"))?;
        let text = |key: &str| json[key].as_str().unwrap_or_default().to_string();
        let title = text("title");
        Ok(Self {
            number,
            kind: IssueKind::from_title(&title),
            title,
            state: text("state"),
            body: text("body"),
            url: text("html_url"),
        })
    }
}

/// Recusa com o próximo passo que o comando imprime antes do `Erro:`.
#[derive(Debug)]
pub struct Refusal {
    pub next: String,
    pub message: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for Refusal {}

pub fn refuse<T>(next: &str, message: impl Into<String>) -> Result<T> {
    Err(anyhow::Error::new(Refusal {
        next: next.to_string(),
        message: message.into(),
    }))
}

pub struct GitHub {
    repository: String,
    gh: bool,
}

impl GitHub {
    pub fn detect(harness: &Harness) -> Result<Self> {
        let repository = config_get(&harness.config_file("main.yml"), "harness.repository")?;
        if !valid_repository(&repository) {
            return refuse(
                NEXT_REPOSITORY,
                format!("harness.repository '{repository}' não está no formato dono/nome"),
            );
        }
        let gh = silent_success("gh", &["auth", "status"]);
        if !gh && !silent_runs("curl", &["--version"]) {
            return refuse(
                NEXT_INSTALL,
                "nem o gh nem o curl foram encontrados: instale um dos dois para ler as issues do harness",
            );
        }
        Ok(Self { repository, gh })
    }

    pub fn can_write(&self) -> bool {
        self.gh
    }

    pub fn repository(&self) -> &str {
        &self.repository
    }

    pub fn issue_url(&self, number: u64) -> String {
        format!("https://github.com/{}/issues/{number}", self.repository)
    }

    pub fn get(&self, endpoint: &str) -> Result<Response> {
        let output = if self.gh {
            Command::new("gh")
                .args(["api", "--include", endpoint])
                .stdin(Stdio::null())
                .output()
        } else {
            Command::new("curl")
                .args(["-sS", "-i", "-H", "Accept: application/vnd.github+json"])
                .arg(format!("{API}{endpoint}"))
                .stdin(Stdio::null())
                .output()
        }?;
        response_of(&output)
    }

    pub fn issue(&self, number: u64) -> Result<Issue> {
        let response = self.get(&self.endpoint(&format!("issues/{number}")))?;
        if response.status == NOT_FOUND {
            return refuse(
                NEXT_NUMBER,
                format!("a issue #{number} não existe em {}", self.repository),
            );
        }
        let response = ensure_ok(response, &format!("a issue #{number}"))?;
        Issue::from_json(&response.json)
    }

    pub fn comments(&self, number: u64) -> Result<Vec<String>> {
        let endpoint = self.endpoint(&format!("issues/{number}/comments?per_page=100"));
        let response = ensure_ok(
            self.get(&endpoint)?,
            &format!("os comentários da issue #{number}"),
        )?;
        Ok(items(&response.json)
            .iter()
            .map(|comment| comment["body"].as_str().unwrap_or_default().to_string())
            .collect())
    }

    pub fn release_published(&self, version: &str) -> Result<bool> {
        let response = self.get(&self.endpoint(&format!("releases/tags/v{version}")))?;
        if response.status == NOT_FOUND {
            return Ok(false);
        }
        let response = ensure_ok(response, &format!("a release v{version}"))?;
        Ok(!response.json["draft"].as_bool().unwrap_or(false))
    }

    pub fn my_open_issues(&self) -> Result<Vec<Issue>> {
        if !self.gh {
            bail!("a lista das issues do usuário só sai com o gh autenticado");
        }
        let user = ensure_ok(self.get("user")?, "o usuário do gh")?;
        let login = user.json["login"]
            .as_str()
            .ok_or_else(|| anyhow!("o GitHub não informou o login do usuário do gh"))?;
        let endpoint = self.endpoint(&format!("issues?state=open&creator={login}&per_page=100"));
        let response = ensure_ok(self.get(&endpoint)?, "as issues do usuário")?;
        items(&response.json)
            .iter()
            .filter(|item| item.get("pull_request").is_none())
            .map(Issue::from_json)
            .collect()
    }

    pub fn send(&self, method: Method, endpoint: &str, body: &Value) -> Result<Response> {
        if !self.gh {
            bail!("a escrita no GitHub só sai com o gh autenticado");
        }
        let mut child = Command::new("gh")
            .args([
                "api",
                "--include",
                "--method",
                method.text(),
                endpoint,
                "--input",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(serde_json::to_string(body)?.as_bytes())?;
        }
        let response = response_of(&child.wait_with_output()?)?;
        if !response.is_success() {
            return refuse(
                NEXT_WRITE,
                format!(
                    "o GitHub recusou a escrita (HTTP {}): {}",
                    response.status,
                    response.message()
                ),
            );
        }
        Ok(response)
    }

    /// Endpoint relativo ao repositório do harness.
    pub fn endpoint(&self, path: &str) -> String {
        format!("repos/{}/{path}", self.repository)
    }
}

fn items(json: &Value) -> &[Value] {
    json.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn silent(program: &str, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

fn silent_success(program: &str, args: &[&str]) -> bool {
    silent(program, args).is_ok_and(|status| status.success())
}

fn silent_runs(program: &str, args: &[&str]) -> bool {
    silent(program, args).is_ok()
}

fn response_of(output: &Output) -> Result<Response> {
    parse_response(&String::from_utf8_lossy(&output.stdout)).map_err(|error| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow!("{error}: {}", stderr.trim())
    })
}

fn ensure_ok(response: Response, what: &str) -> Result<Response> {
    if response.is_success() {
        return Ok(response);
    }
    let status = response.status;
    if status == FORBIDDEN || status == TOO_MANY_REQUESTS {
        return refuse(
            NEXT_RATE_LIMIT,
            format!("a API do GitHub recusou a leitura (HTTP {status}): espere o limite de requisições ou autentique o gh com gh auth login"),
        );
    }
    refuse(
        &format!("conferir {what} e rodar o comando de novo"),
        format!(
            "o GitHub respondeu HTTP {status} ao ler {what}: {}",
            response.message()
        ),
    )
}

fn parse_response(raw: &str) -> Result<Response> {
    let normalized = raw.replace("\r\n", "\n");
    let mut rest = normalized.as_str();
    let mut status = None;
    while rest.starts_with("HTTP/") {
        let (headers, body) = rest.split_once("\n\n").unwrap_or((rest, ""));
        status = headers
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok());
        rest = body;
    }
    let status =
        status.ok_or_else(|| anyhow!("a resposta do GitHub não trouxe a linha de status HTTP"))?;
    let body = rest.trim();
    let json = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(body).map_err(|error| {
            anyhow!("o GitHub respondeu HTTP {status} com um JSON inválido: {error}")
        })?
    };
    Ok(Response { status, json })
}

fn valid_repository(value: &str) -> bool {
    let Some((owner, name)) = value.split_once('/') else {
        return false;
    };
    [owner, name].iter().all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_response_reads_the_status_and_the_json() {
        let response = parse_response("HTTP/2.0 200 OK\r\nx: y\r\n\r\n{\"a\":1}").unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.json, serde_json::json!({"a": 1}));
    }

    #[test]
    fn parse_response_skips_intermediate_header_blocks() {
        let raw = "HTTP/1.1 200 Connection established\n\nHTTP/2 404\n\n{}";
        let response = parse_response(raw).unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.json, serde_json::json!({}));
    }

    #[test]
    fn parse_response_without_a_status_line_is_an_error() {
        let error = parse_response("gh: not found\n").err().unwrap();
        assert!(error.to_string().contains("HTTP"), "{error}");
    }

    #[test]
    fn repository_accepts_only_owner_and_name() {
        assert!(valid_repository("Ishtar-Sink/Vostok"));
        assert!(valid_repository("a.b/c_d-1"));
        for value in ["a/b/c", "a", "a/ b", "/b", "a/"] {
            assert!(!valid_repository(value), "{value}");
        }
    }
}
