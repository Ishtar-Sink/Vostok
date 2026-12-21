//! Servidor do painel nos testes: subir o processo, token da página, POST confiável e projeto com tarefa a conferir.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::Project;

/// O processo do painel, encerrado ao fim do teste.
pub struct Running {
    pub child: Child,
    pub address: SocketAddr,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn vostok() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vostok"))
}

pub fn start(folder: &Path) -> Running {
    let child = vostok()
        .args(["painel", "--sem-navegador", "--porta", "0", "--pasta"])
        .arg(folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    running(child)
}

pub fn running(mut child: Child) -> Running {
    let mut line = String::new();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    output.read_line(&mut line).unwrap();
    // O painel segue escrevendo na saída; um pipe fechado derrubaria o envio.
    std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
    let url = line
        .split_whitespace()
        .last()
        .unwrap_or_else(|| panic!("sem URL na saída: {line:?}"));
    let address = url
        .strip_prefix("http://")
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or_else(|| panic!("URL inesperada: {url}"))
        .parse()
        .unwrap();
    Running { child, address }
}

pub fn status_line(response: &str) -> &str {
    response.lines().next().unwrap_or_default()
}

/// Resposta crua: cabeçalhos em texto e corpo em bytes.
pub struct Raw {
    pub head: String,
    pub body: Vec<u8>,
}

impl Raw {
    pub fn status(&self) -> &str {
        status_line(&self.head)
    }

    pub fn header(&self, name: &str) -> Option<String> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
    }
}

pub fn get_raw(address: SocketAddr, target: &str, range: Option<&str>) -> Raw {
    let range = range
        .map(|value| format!("Range: bytes={value}\r\n"))
        .unwrap_or_default();
    let raw = format!("GET {target} HTTP/1.1\r\nHost: x\r\n{range}Connection: close\r\n\r\n");
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(raw.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    let split = bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("resposta sem cabeçalhos: {bytes:?}"));
    Raw {
        head: String::from_utf8_lossy(&bytes[..split]).into_owned(),
        body: bytes[split + 4..].to_vec(),
    }
}

pub const WRITABLE_TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";

pub const REVIEW_ROUTE: &str = "/api/tarefas/SPEC-001/TASK-01/evidencias/EV-01";

pub const DEFAULT_VERIFICATION: &str = "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n";

/// Projeto com o harness extraído e a TASK-01 em pasta, em execução, com `saida.txt` a conferir.
pub fn writable_project_with(verification: &str) -> Project {
    let project = Project::new();
    let root = project.root();
    fs::write(root.join("valor.txt"), "a\n").unwrap();
    let task = root.join(WRITABLE_TASK);
    fs::create_dir_all(&task).unwrap();
    let files = [
        ("estado.yml", "id: TASK-01\nspec: SPEC-001\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: []\ncovers: [RF-01]\ntype: tarefa\nlabels: [SPEC-001, simples]\nstatus: pending\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n"),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n"),
        ("verificacao.md", verification),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n"),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhes.\n"),
        ("registro.md", "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n"),
    ];
    for (name, content) in files {
        fs::write(task.join(name), content).unwrap();
    }
    for args in [
        ["task", "adjust", "record-manual", "SPEC-001", "TASK-01"].as_slice(),
        ["task", "approve", "approve", "SPEC-001", "TASK-01"].as_slice(),
        ["task", "start", "SPEC-001", "TASK-01"].as_slice(),
        ["task", "evidence", "SPEC-001", "TASK-01"].as_slice(),
    ] {
        project.vostok().args(args).assert().success();
    }
    project
}

pub fn writable_project() -> Project {
    writable_project_with(DEFAULT_VERIFICATION)
}

pub fn page_token(address: SocketAddr) -> String {
    let body = String::from_utf8(get_raw(address, "/", None).body).unwrap();
    let marker = "<meta name=\"vostok-token\" content=\"";
    let start = body
        .find(marker)
        .unwrap_or_else(|| panic!("página sem token: {body}"))
        + marker.len();
    body[start..]
        .split('"')
        .next()
        .unwrap_or_default()
        .to_string()
}

pub fn trusted(address: SocketAddr, host: &str, token: &str) -> Vec<(String, String)> {
    let port = address.port();
    vec![
        ("Host".to_string(), format!("{host}:{port}")),
        ("Origin".to_string(), format!("http://{host}:{port}")),
        ("X-Vostok-Token".to_string(), token.to_string()),
    ]
}

pub fn send(
    address: SocketAddr,
    method: &str,
    target: &str,
    headers: &[(String, String)],
    body: &str,
) -> Raw {
    let mut raw = format!("{method} {target} HTTP/1.1\r\n");
    if !headers.iter().any(|(name, _)| name == "Host") {
        raw.push_str("Host: x\r\n");
    }
    for (name, value) in headers {
        raw.push_str(&format!("{name}: {value}\r\n"));
    }
    raw.push_str(&format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ));
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(raw.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    let split = bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("resposta sem cabeçalhos: {bytes:?}"));
    Raw {
        head: String::from_utf8_lossy(&bytes[..split]).into_owned(),
        body: bytes[split + 4..].to_vec(),
    }
}

pub fn post(address: SocketAddr, target: &str, headers: &[(String, String)], body: &str) -> Raw {
    send(address, "POST", target, headers, body)
}

pub fn task_file(project: &Project, name: &str) -> String {
    fs::read_to_string(project.root().join(WRITABLE_TASK).join(name)).unwrap_or_default()
}

pub fn body_text(raw: &Raw) -> String {
    String::from_utf8_lossy(&raw.body).into_owned()
}
