//! gh e curl falsos no PATH dos testes, sem rede (SPEC-114, RNF-02).

use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use assert_cmd::Command;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::Project;

/// Endpoint do repositório do harness do pacote (`harness.repository`).
pub const REPO: &str = "repos/Ishtar-Sink/Vostok";
/// Nome de máquina do uname falso, ausente dos relatos dos testes.
pub const MACHINE: &str = "maquina-falsa";

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/github/fake-github.sh"
);

/// Pasta temporária com os executáveis falsos em `bin/` e as respostas gravadas pelo teste.
pub struct FakeGitHub {
    dir: TempDir,
    responses: Cell<usize>,
}

impl FakeGitHub {
    pub fn new() -> Self {
        Self::with_tools(&["gh", "curl"])
    }

    pub fn without_gh() -> Self {
        Self::with_tools(&["curl"])
    }

    pub fn without_tools() -> Self {
        Self::with_tools(&[])
    }

    fn with_tools(tools: &[&str]) -> Self {
        let dir = TempDir::new().expect("criar pasta temporária");
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).expect("criar bin");
        for tool in tools {
            let target = bin.join(tool);
            std::fs::copy(SCRIPT, &target).expect("copiar o falso");
            #[cfg(unix)]
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))
                .expect("permissão do falso");
        }
        Self {
            dir,
            responses: Cell::new(0),
        }
    }

    /// `gh auth status` passa a sair com 0.
    pub fn authenticated(self) -> Self {
        std::fs::write(self.dir.path().join("gh-auth"), "0\n").expect("gravar gh-auth");
        self
    }

    /// Põe em bin/ um uname só com echo, porque o check chama uname -n e o PATH do teste só tem os falsos.
    pub fn with_uname(self) -> Self {
        let target = self.dir.path().join("bin").join("uname");
        std::fs::write(&target, format!("#!/bin/sh\necho {MACHINE}\n")).expect("gravar o uname");
        #[cfg(unix)]
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))
            .expect("permissão do uname");
        self
    }

    /// Cadastra a resposta de `method endpoint`; a última cadastrada para a mesma rota vence.
    pub fn respond(&self, method: &str, endpoint: &str, status: u16, json: &str) -> &Self {
        let index = self.responses.get();
        self.responses.set(index + 1);
        let file = format!("resposta-{index}.txt");
        let body = format!("HTTP/2.0 {status}\ncontent-type: application/json\n\n{json}\n");
        std::fs::write(self.dir.path().join(&file), body).expect("gravar a resposta");
        let mut routes = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.path().join("rotas"))
            .expect("abrir rotas");
        writeln!(routes, "{method} {endpoint} {file}").expect("gravar a rota");
        self
    }

    /// Cadastra a resposta de um `GET` relativo a [`REPO`].
    pub fn get(&self, path: &str, status: u16, json: &str) -> &Self {
        self.respond("GET", &format!("{REPO}/{path}"), status, json)
    }

    /// Põe no comando o `PATH` só com os falsos e a pasta das respostas.
    pub fn apply<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("PATH", self.dir.path().join("bin"))
            .env("VOSTOK_FAKE_GITHUB", self.dir.path())
    }

    /// Roda `vostok <args>` no projeto com os falsos: código, stdout e stderr.
    pub fn run(&self, project: &Project, args: &[&str]) -> (i32, String, String) {
        let mut command = project.vostok();
        let output = self
            .apply(&mut command)
            .args(args)
            .output()
            .expect("rodar o vostok");
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8(output.stdout).expect("stdout em UTF-8"),
            String::from_utf8(output.stderr).expect("stderr em UTF-8"),
        )
    }

    pub fn calls(&self) -> String {
        self.read("chamadas.log")
    }

    pub fn stdin(&self) -> String {
        self.read("entrada.log")
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }
}

/// Issue aberta do repositório do harness com o `title` dado.
pub fn issue_json(number: u64, title: &str) -> String {
    serde_json::json!({
        "number": number,
        "title": title,
        "state": "open",
        "body": "Comportamento atual: trava.",
        "html_url": format!("https://github.com/Ishtar-Sink/Vostok/issues/{number}"),
    })
    .to_string()
}

/// Lista de comentários com a resposta da correção citando `version`.
pub fn fix_comment(version: &str) -> String {
    let body = format!(
        "<!-- vostok:fix -->\nCorrigido na versão {version} (SPEC-200).\n\n1. Reinstale.\n2. Rode vostok update."
    );
    serde_json::json!([{ "body": body }]).to_string()
}

pub fn release_json(draft: bool) -> String {
    serde_json::json!({ "tag_name": "v999.0.0", "draft": draft }).to_string()
}

/// Os 12 primeiros caracteres do SHA-256 em hexadecimal minúsculo, como o `Versão:` da CLI.
pub fn short_hash(content: &str) -> String {
    let digest = Sha256::digest(content.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex[..12].to_string()
}

pub fn assert_ends_with(stdout: &str, lines: &[&str]) {
    let expected = format!("{}\n", lines.join("\n"));
    assert!(
        stdout.ends_with(&expected),
        "esperado no fim:\n{expected}\nsaída:\n{stdout}"
    );
}

pub fn assert_line(stdout: &str, line: &str) {
    assert!(
        stdout.lines().any(|found| found == line),
        "sem a linha {line:?}:\n{stdout}"
    );
}

pub fn json_of(stdout: &str) -> serde_json::Value {
    serde_json::from_str(stdout).unwrap_or_else(|_| panic!("JSON inválido:\n{stdout}"))
}

pub fn comments(number: u64) -> String {
    format!("issues/{number}/comments?per_page=100")
}

pub fn with_bug_answered(fake: &FakeGitHub, number: u64, version: &str, published: bool) {
    let title = format!("[harness-bug] Trava {number}");
    fake.get(
        &format!("issues/{number}"),
        200,
        &issue_json(number, &title),
    );
    fake.get(&comments(number), 200, &fix_comment(version));
    let release = format!("releases/tags/v{version}");
    if published {
        fake.get(&release, 200, &release_json(false));
    } else {
        fake.get(&release, 404, r#"{"message":"Not Found"}"#);
    }
}

pub fn logged_in(fake: &FakeGitHub, issues: &[String]) {
    fake.respond("GET", "user", 200, r#"{"login":"alguem"}"#);
    let list = format!("[{}]", issues.join(","));
    fake.get("issues?state=open&creator=alguem&per_page=100", 200, &list);
}
