//! Testes de ponta a ponta do `vostok painel` somente leitura: rotas GET, 405, rotas removidas, plano desatualizado e aviso ao vivo (SPEC-042).
#![cfg(feature = "painel")]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::Project;

const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";

/// O processo do painel, encerrado ao fim do teste.
struct Running {
    child: Child,
    address: SocketAddr,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(folder: &Path) -> Running {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vostok"))
        .args(["painel", "--sem-navegador", "--porta", "0", "--pasta"])
        .arg(folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    // O painel segue escrevendo na saída (o registro de ajuste imprime); um pipe fechado o derrubaria.
    std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
    let address = line
        .split_whitespace()
        .last()
        .and_then(|url| url.strip_prefix("http://"))
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or_else(|| panic!("sem URL na saída: {line:?}"))
        .parse()
        .unwrap();
    Running { child, address }
}

fn request(address: SocketAddr, method: &str, target: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let raw = format!(
        "{method} {target} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(raw.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

fn get(address: SocketAddr, target: &str) -> String {
    request(address, "GET", target, "")
}

fn assert_status(response: &str, status: &str) {
    let line = response.lines().next().unwrap_or_default();
    assert!(line.contains(&format!(" {status} ")), "{response}");
}

fn write(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(project: &Project, relative: &str) -> String {
    fs::read_to_string(project.root().join(relative)).unwrap_or_default()
}

fn spec_with_plan(approved_hash: &str, status: &str, plan_hash: Option<&str>) -> Project {
    let project = Project::new();
    write(
        &project,
        "vostok/work/specs/refined/SPEC-001-plano.md",
        &format!("---\nid: SPEC-001\ntitle: \"Plano\"\nstatus: {status}\ntype: fix\napproved_hash: {approved_hash}\n---\n\n# Plano\n"),
    );
    if let Some(plan_hash) = plan_hash {
        write(
            &project,
            "vostok/work/plans/SPEC-001.md",
            &format!("---\nspec: SPEC-001\nspec_hash: {plan_hash}\n---\n\n# Plano de tarefas\n"),
        );
    }
    project
}

fn assert_plan_fields(project: &Project, expected: &str) {
    let running = start(project.root());
    for target in ["/api/visao", "/api/specs/SPEC-001"] {
        let response = get(running.address, target);
        assert_status(&response, "200");
        assert!(response.contains(expected), "{response}");
    }
}

#[test]
fn plan_outdated_true_when_the_spec_was_approved_again() {
    let project = spec_with_plan("novo", "approved", Some("antigo"));
    assert_plan_fields(&project, "\"plan\":true,\"plan_outdated\":true");
}

#[test]
fn plan_outdated_false_when_the_hashes_match() {
    let project = spec_with_plan("abc", "approved", Some("abc"));
    assert_plan_fields(&project, "\"plan\":true,\"plan_outdated\":false");
}

#[test]
fn plan_outdated_true_when_the_spec_lost_the_approval() {
    let project = spec_with_plan("null", "refined", Some("abc"));
    assert_plan_fields(&project, "\"plan\":true,\"plan_outdated\":true");
}

#[test]
fn plan_outdated_false_without_a_plan() {
    let project = spec_with_plan("abc", "approved", None);
    assert_plan_fields(&project, "\"plan\":false,\"plan_outdated\":false");
}

#[test]
fn ct01_two_panels_run_together_each_with_its_own_brand() {
    let ai_hub = Project::new();
    let atria = Project::new();
    let documents = "vostok/config/documents.yml";
    let branded =
        read(&atria, documents).replacen("primary: \"#6d28d9\"", "primary: \"#0f766e\"", 1);
    write(&atria, documents, &branded);

    let first = start(ai_hub.root());
    let second = start(atria.root());
    assert_ne!(first.address.port(), second.address.port());
    assert_eq!(first.address.ip().to_string(), "127.0.0.1");
    assert_eq!(second.address.ip().to_string(), "127.0.0.1");

    let first_brand = get(first.address, "/api/marca");
    let second_brand = get(second.address, "/api/marca");
    assert_status(&first_brand, "200");
    assert_status(&second_brand, "200");
    assert!(first_brand.contains("#6d28d9"), "{first_brand}");
    assert!(!first_brand.contains("#0f766e"), "{first_brand}");
    assert!(second_brand.contains("#0f766e"), "{second_brand}");
}

/// Abre o WebSocket do aviso ao vivo e confere a mensagem `conectado`.
fn open_live(address: SocketAddr) -> TcpStream {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
        .write_all(b"GET /api/ao-vivo HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n")
        .unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    assert_eq!(next_message(&mut stream), "conectado");
    stream
}

/// Lê um quadro de texto curto do servidor (sem máscara, menos de 126 bytes).
fn next_message(stream: &mut TcpStream) -> String {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).unwrap();
    let mut payload = vec![0u8; usize::from(header[1] & 0x7f)];
    stream.read_exact(&mut payload).unwrap();
    String::from_utf8(payload).unwrap()
}

/// Trecho de uma tarefa na resposta, do `id` dela até o fim do objeto.
fn task_json<'a>(response: &'a str, id: &str) -> &'a str {
    let marker = format!("\"id\":\"{id}\"");
    let start = response
        .find(&marker)
        .unwrap_or_else(|| panic!("sem {id}: {response}"));
    let end = start + response[start..].find('}').unwrap();
    &response[start..end]
}

fn planned_spec(project: &Project) {
    write(
        project,
        "vostok/work/specs/refined/SPEC-001-plano.md",
        "---\nid: SPEC-001\ntitle: \"Plano\"\nstatus: planned\ntype: fix\napproved_hash: abc\n---\n\n# Plano\n",
    );
}

fn state_only(project: &Project, id: &str, fields: &str) {
    write(
        project,
        &format!("vostok/work/tasks/SPEC-001/{id}/estado.yml"),
        &format!("id: {id}\ntitle: \"Tarefa {id}\"\n{fields}status: pending\n"),
    );
}

fn assert_task_facts(response: &str, id: &str, wave: &str, profile: &str, persona: &str) {
    let task = task_json(response, id);
    for expected in [
        format!("\"wave\":\"{wave}\""),
        format!("\"profile\":\"{profile}\""),
        format!("\"persona\":\"{persona}\""),
    ] {
        assert!(task.contains(&expected), "{id} sem {expected}: {task}");
    }
}

#[test]
fn api_campos_sem_registro_iguais_ao_task_status() {
    let project = Project::new();
    planned_spec(&project);
    state_only(&project, "TASK-01", "effort: simples\ndepends_on: []\n");
    state_only(
        &project,
        "TASK-02",
        "effort: complexa\ndepends_on: [TASK-01]\n",
    );
    let status = project
        .vostok()
        .args(["task", "status", "SPEC-001"])
        .output()
        .unwrap();
    let table = String::from_utf8_lossy(&status.stdout).to_string();
    let row = |id: &str| -> Vec<String> {
        let line = table
            .lines()
            .find(|line| line.starts_with(&format!("| {id} ")))
            .unwrap_or_else(|| panic!("sem {id}: {table}"));
        line.split('|')
            .map(|cell| cell.trim().to_string())
            .collect()
    };
    assert_eq!(
        (row("TASK-01")[4].as_str(), row("TASK-01")[6].as_str()),
        ("mecanica", "1")
    );
    assert_eq!(
        (row("TASK-02")[4].as_str(), row("TASK-02")[6].as_str()),
        ("julgamento", "2")
    );
    let running = start(project.root());
    for target in ["/api/visao", "/api/specs/SPEC-001"] {
        let response = get(running.address, target);
        assert_status(&response, "200");
        assert_task_facts(&response, "TASK-01", "1", "mecanica", "");
        assert_task_facts(&response, "TASK-02", "2", "julgamento", "");
    }
    let response = get(running.address, "/api/tarefas/SPEC-001/TASK-02");
    assert_status(&response, "200");
    for expected in [
        "\"wave\":\"2\"",
        "\"profile\":\"julgamento\"",
        "\"persona\":\"\"",
    ] {
        assert!(response.contains(expected), "sem {expected}: {response}");
    }
}

#[test]
fn api_campos_registrados_valem_e_ciclo_fica_vazio() {
    let project = Project::new();
    planned_spec(&project);
    state_only(&project, "TASK-01", "depends_on: []\n");
    state_only(
        &project,
        "TASK-02",
        "wave: 7\nprofile: padrao\npersona: qa\neffort: simples\ndepends_on: [TASK-01]\n",
    );
    state_only(&project, "TASK-03", "depends_on: [TASK-04]\n");
    state_only(&project, "TASK-04", "depends_on: [TASK-03]\n");
    state_only(
        &project,
        "TASK-05",
        "wave: null\nprofile: null\npersona: \"-\"\ndepends_on: []\n",
    );
    let running = start(project.root());
    for target in ["/api/visao", "/api/specs/SPEC-001"] {
        let response = get(running.address, target);
        assert_status(&response, "200");
        assert_task_facts(&response, "TASK-02", "7", "padrao", "qa");
        assert_task_facts(&response, "TASK-03", "", "", "");
        assert_task_facts(&response, "TASK-05", "1", "", "");
    }
    for (task, wave, profile, persona) in [
        ("TASK-02", "7", "padrao", "qa"),
        ("TASK-03", "", "", ""),
        ("TASK-05", "1", "", ""),
    ] {
        let response = get(running.address, &format!("/api/tarefas/SPEC-001/{task}"));
        assert_status(&response, "200");
        for expected in [
            format!("\"wave\":\"{wave}\""),
            format!("\"profile\":\"{profile}\""),
            format!("\"persona\":\"{persona}\""),
        ] {
            assert!(
                response.contains(&expected),
                "{task} sem {expected}: {response}"
            );
        }
    }
}

/// As duas rotas de `Layout::file` para o mesmo caminho, já com os escapes da URL.
fn file_routes(encoded_path: &str) -> [String; 2] {
    [
        format!("/arquivos/{encoded_path}"),
        format!("/api/arquivo?caminho={encoded_path}"),
    ]
}

/// Valores do cabeçalho na resposta crua; o nome é comparado sem caixa, como no HTTP.
fn header_values(response: &str, name: &str) -> Vec<String> {
    let (head, _) = response.split_once("\r\n\r\n").unwrap_or((response, ""));
    head.split("\r\n")
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim().to_string())
        .collect()
}

fn assert_header(response: &str, name: &str, expected: &str) {
    assert_eq!(
        header_values(response, name),
        [expected],
        "{name}: {response}"
    );
}

fn assert_nosniff(response: &str) {
    assert_header(response, "X-Content-Type-Options", "nosniff");
}

fn assert_only_downloads(response: &str, file_name: &str) {
    assert_status(response, "200");
    assert_header(response, "Content-Type", "application/octet-stream");
    assert_header(
        response,
        "Content-Disposition",
        &format!("attachment; filename=\"{file_name}\""),
    );
    assert_nosniff(response);
}

fn assert_opens_as(response: &str, content_type: &str) {
    assert_status(response, "200");
    assert_header(response, "Content-Type", content_type);
    assert!(
        header_values(response, "Content-Disposition").is_empty(),
        "{response}"
    );
    assert_nosniff(response);
}

#[test]
fn seguranca_html_svg_e_outros_tipos_so_baixam_nas_duas_rotas() {
    let project = Project::new();
    let names = [
        "caso.html",
        "maiusculo.HTML",
        "imagem.svg",
        "misto.SvG",
        "pagina.xhtml",
        "folha.pdf",
        "sem-extensao",
        "antigo.htm",
    ];
    let folders = [
        "vostok/work/tasks/SPEC-001/TASK-01/evidencias",
        "vostok/work/.archive/SPEC-000/tasks/TASK-01/evidencias",
        "vostok/work",
        "vostok/config",
    ];
    for folder in folders {
        for name in names {
            write(
                &project,
                &format!("{folder}/{name}"),
                "<script>ataque()</script>",
            );
        }
    }
    let running = start(project.root());
    for folder in folders {
        for name in names {
            for route in file_routes(&format!("{folder}/{name}")) {
                assert_only_downloads(&get(running.address, &route), name);
            }
        }
    }
}

#[test]
fn seguranca_documentos_finais_abrem_em_sandbox() {
    const DOCS: &str = "vostok/work/.archive/SPEC-000/docs";
    let project = Project::new();
    let documents = ["executivo.html", "tecnico.html", "evidencias.html"];
    for name in documents {
        write(&project, &format!("{DOCS}/{name}"), "<h1>documento</h1>");
    }
    // `EXECUTIVO.HTML` fica em outra spec: num disco sem distinção de caixa, seria o próprio executivo.html.
    let others = [
        format!("{DOCS}/outro.html"),
        format!("{DOCS}/assets/executivo.html"),
        "vostok/work/.archive/SPEC-002/docs/EXECUTIVO.HTML".to_string(),
        "vostok/work/.archive/SPEC-000/executivo.html".to_string(),
        "vostok/work/.archive/SPEC-000/x/docs/executivo.html".to_string(),
        "vostok/work/docs/executivo.html".to_string(),
    ];
    for path in &others {
        write(&project, path, "<script>ataque()</script>");
    }
    #[cfg(unix)]
    let shortcut = {
        write(
            &project,
            "vostok/work/alvo.html",
            "<script>ataque()</script>",
        );
        let shortcut = "vostok/work/.archive/SPEC-003/docs/executivo.html".to_string();
        let link = project.root().join(&shortcut);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(project.root().join("vostok/work/alvo.html"), link).unwrap();
        shortcut
    };
    let running = start(project.root());
    for name in documents {
        for route in file_routes(&format!("{DOCS}/{name}")) {
            let response = get(running.address, &route);
            assert_opens_as(&response, "text/html; charset=utf-8");
            assert_header(
                &response,
                "Content-Security-Policy",
                "sandbox allow-scripts allow-downloads",
            );
        }
    }
    for path in &others {
        let name = path.rsplit('/').next().unwrap();
        for route in file_routes(path) {
            let response = get(running.address, &route);
            assert_only_downloads(&response, name);
            assert!(
                header_values(&response, "Content-Security-Policy").is_empty(),
                "{response}"
            );
        }
    }
    #[cfg(unix)]
    for route in file_routes(&shortcut) {
        assert_only_downloads(&get(running.address, &route), "executivo.html");
    }
}

#[test]
fn seguranca_png_com_html_vai_como_imagem_com_nosniff() {
    let project = Project::new();
    let path = format!("{FOLDER}/evidencias/falso.png");
    write(&project, &path, "<html><script>ataque()</script></html>");
    let running = start(project.root());
    for route in file_routes(&path) {
        assert_opens_as(&get(running.address, &route), "image/png");
    }
}

#[test]
fn seguranca_nome_limpo_no_cabecalho() {
    let project = Project::new();
    let cases = [
        ("a\"b\nc.html", "a%22b%0Ac.html", "a_b_c.html"),
        ("a\r\nb.zip", "a%0D%0Ab.zip", "a__b.zip"),
        ("relatório.zip", "relat%C3%B3rio.zip", "relat_rio.zip"),
    ];
    for (real_name, _, _) in cases {
        write(&project, &format!("{FOLDER}/evidencias/{real_name}"), "x");
    }
    let running = start(project.root());
    for (_, encoded, clean) in cases {
        for route in file_routes(&format!("{FOLDER}/evidencias/{encoded}")) {
            let response = get(running.address, &route);
            assert_only_downloads(&response, clean);
            let (head, _) = response.split_once("\r\n\r\n").unwrap();
            assert!(head.is_ascii(), "{head}");
            let header_names: Vec<&str> = head
                .split("\r\n")
                .skip(1)
                .filter_map(|line| line.split_once(':').map(|(key, _)| key))
                .collect();
            assert!(
                header_names
                    .iter()
                    .all(|key| !key.contains(' ') && !key.contains('"')),
                "{head}"
            );
            assert_eq!(head.matches("Content-Disposition").count(), 1, "{head}");
        }
    }
}

#[test]
fn seguranca_videos_com_o_tipo_certo() {
    let project = Project::new();
    let cases = [
        ("video.mp4", "video/mp4"),
        ("video.webm", "video/webm"),
        ("video.mov", "video/quicktime"),
        ("maiusculo.WEBM", "video/webm"),
    ];
    for (name, _) in cases {
        write(&project, &format!("{FOLDER}/evidencias/{name}"), "video");
    }
    let running = start(project.root());
    for (name, content_type) in cases {
        for route in file_routes(&format!("{FOLDER}/evidencias/{name}")) {
            assert_opens_as(&get(running.address, &route), content_type);
        }
    }
}

#[test]
fn seguranca_nosniff_em_toda_resposta() {
    const PLAIN: &str = "text/plain; charset=utf-8";
    let project = Project::new();
    let cases = [
        ("a.png", "image/png"),
        ("a.jpg", "image/jpeg"),
        ("a.md", PLAIN),
        ("a.txt", PLAIN),
        ("a.yml", PLAIN),
        ("a.log", PLAIN),
        ("a.out", PLAIN),
        ("a.diff", PLAIN),
        ("a.csv", PLAIN),
        ("a.json", "application/json; charset=utf-8"),
        ("a.css", "text/css; charset=utf-8"),
        ("a.js", "text/javascript; charset=utf-8"),
    ];
    for (name, _) in cases {
        write(&project, &format!("{FOLDER}/evidencias/{name}"), "conteudo");
    }
    let running = start(project.root());
    for (name, content_type) in cases {
        for route in file_routes(&format!("{FOLDER}/evidencias/{name}")) {
            assert_opens_as(&get(running.address, &route), content_type);
        }
    }
    for route in file_routes("vostok/nao-existe.md") {
        let response = get(running.address, &route);
        assert_status(&response, "404");
        assert_nosniff(&response);
    }
    for route in file_routes("outro/segredo.txt") {
        let response = get(running.address, &route);
        assert_status(&response, "400");
        assert_nosniff(&response);
    }
}

const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-leitura.md";

/// Uma spec refinada com plano, uma tarefa em pasta com evidência e uma spec arquivada com documento.
fn reading_project() -> Project {
    let project = Project::new();
    write(
        &project,
        SPEC_FILE,
        "---\nid: SPEC-001\ntitle: \"Leitura\"\nstatus: approved\ntype: fix\napproved_hash: abc\n---\n\n# Leitura\n",
    );
    write(
        &project,
        "vostok/work/plans/SPEC-001.md",
        "---\nspec: SPEC-001\nspec_hash: abc\n---\n\n# Plano de tarefas\n",
    );
    write(
        &project,
        &format!("{FOLDER}/estado.yml"),
        "id: TASK-01\ntitle: \"Primeira\"\nstatus: approved\ndepends_on: []\n",
    );
    write(&project, &format!("{FOLDER}/execucao.md"), "passos\n");
    write(&project, &format!("{FOLDER}/evidencias/saida.txt"), "ok");
    write(
        &project,
        "vostok/work/.archive/SPEC-000/spec.md",
        "---\nid: SPEC-000\ntitle: \"Antiga\"\nstatus: archived\ntype: fix\n---\n\n# Antiga\n",
    );
    write(
        &project,
        "vostok/work/.archive/SPEC-000/docs/executivo.html",
        "<html></html>",
    );
    project
}

/// As rotas GET do contrato, menos o aviso ao vivo.
fn get_routes() -> Vec<String> {
    vec![
        "/api/visao".to_string(),
        "/api/versao".to_string(),
        "/api/marca".to_string(),
        "/api/documentos".to_string(),
        "/api/pastas?caminho=vostok".to_string(),
        "/api/specs/SPEC-001".to_string(),
        "/api/planos/SPEC-001".to_string(),
        "/api/tarefas/SPEC-001/TASK-01".to_string(),
        format!("/api/arquivo?caminho={FOLDER}/evidencias/saida.txt"),
        format!("/api/fonte?caminho={SPEC_FILE}"),
        format!("/arquivos/{FOLDER}/evidencias/saida.txt"),
    ]
}

/// Caminho e SHA-256 de cada arquivo de `vostok/`, em ordem.
fn vostok_hashes(project: &Project) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                let hash = sha256_hex(&fs::read(&path).unwrap());
                out.push((path.to_string_lossy().into_owned(), hash));
            }
        }
    }
    let mut out = Vec::new();
    walk(&project.harness(), &mut out);
    out.sort();
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    vostok::support::sha256_hex(bytes)
}

#[test]
fn leitura_rotas_get_do_contrato_respondem_200() {
    let project = reading_project();
    let running = start(project.root());
    for target in get_routes() {
        let response = get(running.address, &target);
        assert_status(&response, "200");
    }
    assert!(get(running.address, "/api/visao").contains("\"plan_outdated\""));
    assert!(get(running.address, "/api/specs/SPEC-001").contains("\"markdown\""));
    assert!(get(running.address, "/api/tarefas/SPEC-001/TASK-01").contains("\"files\""));
}

#[test]
fn leitura_post_put_e_delete_sao_405_sem_mudar_os_hashes() {
    let project = reading_project();
    let running = start(project.root());
    let before = vostok_hashes(&project);
    assert!(!before.is_empty());
    for target in [
        "/api/visao",
        "/api/arquivo?caminho=vostok/work/specs",
        "/api/specs/SPEC-001",
        "/api/evidencias",
        "/api/pedidos/anexos",
        "/api/notificacoes/lidas",
    ] {
        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            let response = request(running.address, method, target, "x");
            assert_status(&response, "405");
        }
    }
    assert_eq!(vostok_hashes(&project), before);
    for target in get_routes() {
        assert_status(&get(running.address, &target), "200");
    }
    assert_eq!(vostok_hashes(&project), before);
}

#[test]
fn leitura_rotas_de_comunicacao_sao_404() {
    let project = reading_project();
    let running = start(project.root());
    for target in [
        "/api/atividades",
        "/api/notificacoes",
        "/api/pedidos/PED-001",
        "/api/pedidos/anexos/limites",
        "/api/perguntas-livres",
        "/api/commits",
    ] {
        assert_status(&get(running.address, target), "404");
    }
}

#[test]
fn leitura_visao_sem_campos_da_comunicacao() {
    let project = reading_project();
    let running = start(project.root());
    let overview = get(running.address, "/api/visao");
    for field in [
        "\"questions\"",
        "\"requests\"",
        "\"loop\"",
        "\"respostas_nao_lidas\"",
        "\"notificacoes_nao_lidas\"",
        "\"toast_dismiss_seconds\"",
        "\"last_outcome\"",
    ] {
        assert!(!overview.contains(field), "{field}: {overview}");
    }
    let task = get(running.address, "/api/tarefas/SPEC-001/TASK-01");
    assert_status(&task, "200");
    for field in ["\"manual_evidence\"", "\"attach_limit_mb\""] {
        assert!(!task.contains(field), "{field}: {task}");
    }
}

#[test]
fn leitura_ao_vivo_avisa_a_mudanca_de_status_em_ate_1_s() {
    let project = reading_project();
    let running = start(project.root());
    let mut stream = open_live(running.address);
    std::thread::sleep(Duration::from_millis(100));
    let state = format!("{FOLDER}/estado.yml");
    let changed = read(&project, &state).replace("status: approved", "status: in_progress");
    write(&project, &state, &changed);
    let started = Instant::now();
    assert_eq!(next_message(&mut stream), "mudou");
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn leitura_mudanca_fora_de_work_nao_avisa() {
    let project = reading_project();
    let running = start(project.root());
    let mut stream = open_live(running.address);
    std::thread::sleep(Duration::from_millis(100));
    write(&project, "vostok/rules/project/nova.md", "regra\n");
    stream
        .set_read_timeout(Some(Duration::from_millis(1500)))
        .unwrap();
    let mut byte = [0u8; 1];
    let outcome = stream.read(&mut byte);
    assert!(
        matches!(&outcome, Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)),
        "chegou mensagem: {outcome:?}"
    );
}

// --- Mudanças da tarefa (SPEC-063) ---

fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn body(response: &str) -> serde_json::Value {
    let (_, text) = response.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}: {response}"))
}

/// Projeto com git, a TASK-01 com "Mudar" de `a.txt` e `novo.txt` e a TASK-02 com `b.txt`.
fn changes_project(status: &str, baseline: Option<&str>) -> Project {
    let project = Project::new();
    write(
        &project,
        "vostok/work/specs/refined/SPEC-001-mudancas.md",
        "---\nid: SPEC-001\ntitle: \"Mudanças\"\nstatus: planned\ntype: feature\n---\n\n# Mudanças\n",
    );
    write(&project, "a.txt", "um\ndois\n");
    write(&project, "b.txt", "b\n");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let mut state = format!("id: TASK-01\ntitle: \"Primeira\"\nstatus: {status}\ndepends_on: []\n");
    if let Some(value) = baseline {
        let commit = if value == "HEAD" {
            git(&project, &["rev-parse", "HEAD"])
        } else {
            value.to_string()
        };
        state.push_str(&format!("baseline_commit: {commit}\nbaseline_dirty: []\n"));
    }
    write(&project, &format!("{FOLDER}/estado.yml"), &state);
    write(
        &project,
        &format!("{FOLDER}/execucao.md"),
        "### Mudar\n\n- `a.txt` (alterar): muda.\n- `novo.txt` (criar): cria.\n",
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
        "id: TASK-02\nstatus: approved\n",
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02/execucao.md",
        "### Mudar\n\n- `b.txt` (alterar): outra tarefa.\n",
    );
    project
}

const CHANGES: &str = "/api/tarefas/SPEC-001/TASK-01/mudancas";

fn changes_body(project: &Project) -> serde_json::Value {
    let running = start(project.root());
    let response = get(running.address, CHANGES);
    assert_status(&response, "200");
    body(&response)
}

fn assert_empty(changes: &serde_json::Value, reason: &str, base: serde_json::Value, frozen: bool) {
    assert_eq!(changes["reason"], reason, "{changes}");
    assert_eq!(changes["base"], base, "{changes}");
    assert_eq!(changes["frozen"], frozen, "{changes}");
    assert_eq!(changes["files"], serde_json::json!([]), "{changes}");
}

#[test]
fn mudancas_ao_vivo_traz_alterado_e_criado_com_as_contagens() {
    let project = changes_project("in_progress", Some("HEAD"));
    let commit = git(&project, &["rev-parse", "HEAD"]);
    write(&project, "a.txt", "um\nDOIS\n");
    write(&project, "novo.txt", "x\ny\n");
    write(&project, "b.txt", "B\n");
    let changes = changes_body(&project);
    assert_eq!(changes["base"], commit.as_str());
    assert_eq!(changes["frozen"], false);
    assert_eq!(changes["reason"], serde_json::Value::Null);
    assert_eq!(changes["added"], 3);
    assert_eq!(changes["removed"], 1);
    let files = changes["files"].as_array().unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["a.txt", "novo.txt"], "{changes}");
    assert_eq!(files[0]["action"], "alterado");
    assert_eq!(files[0]["added"], 1);
    assert_eq!(files[0]["removed"], 1);
    assert!(!files[0]["hunks"].as_array().unwrap().is_empty());
    assert_eq!(files[0]["before"], false);
    assert_eq!(files[1]["action"], "criado");
    assert_eq!(files[1]["added"], 2);
    assert_eq!(files[1]["removed"], 0);
}

#[test]
fn mudancas_tarefa_aprovada_responde_nao_iniciada() {
    let project = changes_project("approved", None);
    let changes = changes_body(&project);
    assert_empty(&changes, "nao_iniciada", serde_json::Value::Null, false);
}

#[test]
fn mudancas_sem_base_ou_commit_fora_do_repositorio_responde_sem_base() {
    for baseline in [None, Some("0123456789abcdef0123456789abcdef01234567")] {
        let project = changes_project("in_progress", baseline);
        write(&project, "a.txt", "um\nDOIS\n");
        let changes = changes_body(&project);
        assert_empty(&changes, "sem_base", serde_json::Value::Null, false);
    }
}

#[test]
fn mudancas_sem_alteracao_responde_sem_mudancas() {
    let project = changes_project("in_progress", Some("HEAD"));
    let commit = git(&project, &["rev-parse", "HEAD"]);
    let changes = changes_body(&project);
    assert_empty(&changes, "sem_mudancas", commit.as_str().into(), false);
}

#[test]
fn mudancas_concluida_sem_arquivo_responde_nao_gravada() {
    let project = changes_project("done", Some("HEAD"));
    write(&project, "a.txt", "um\nDOIS\n");
    let changes = changes_body(&project);
    assert_empty(&changes, "nao_gravada", serde_json::Value::Null, true);
}

#[test]
fn mudancas_concluida_devolve_o_arquivo_sem_recalcular() {
    let project = changes_project("done", Some("HEAD"));
    let frozen = r#"{"base":"abc1234","frozen":true,"reason":null,"added":1,"removed":0,"files":[{"path":"congelado.txt","action":"criado","added":1,"removed":0,"hunks":["@@ -0,0 +1 @@\n+x"],"before":false}]}"#;
    write(&project, &format!("{FOLDER}/mudancas.json"), frozen);
    write(&project, "a.txt", "um\nDOIS\n");
    let running = start(project.root());
    let response = get(running.address, CHANGES);
    assert_status(&response, "200");
    let expected: serde_json::Value = serde_json::from_str(frozen).unwrap();
    assert_eq!(body(&response), expected);
    let task = get(running.address, "/api/tarefas/SPEC-001/TASK-01");
    assert_status(&task, "200");
    assert!(!task.contains("mudancas.json"), "{task}");
}

#[test]
fn mudancas_rota_igual_ao_relatorio_da_cli() {
    let project = changes_project("in_progress", Some("HEAD"));
    write(&project, "a.txt", "um\nDOIS\n");
    let changes = changes_body(&project);
    let harness = vostok::harness::Harness {
        root: project.harness(),
    };
    let expected = vostok::changes::report(&harness, "SPEC-001", "TASK-01").unwrap();
    assert_eq!(changes, expected);
}

#[test]
fn mudancas_tarefa_inexistente_ou_segmento_invalido_e_404() {
    let project = changes_project("in_progress", Some("HEAD"));
    let running = start(project.root());
    for target in [
        "/api/tarefas/SPEC-001/TASK-99/mudancas",
        "/api/tarefas/SPEC-001/..%2FTASK-01/mudancas",
    ] {
        assert_status(&get(running.address, target), "404");
    }
}

// --- Frases da diff (SPEC-063) ---

const LINES_BEFORE: &str = "linha01\nlinha02\nlinha03\nlinha04\nlinha05\nlinha06\nlinha07\nlinha08\nlinha09\nlinha10\nlinha11\nlinha12\nlinha13\nlinha14\nlinha15\nlinha16\nlinha17\nlinha18\nlinha19\nlinha20\n";

fn lines_after(changed: &[&str]) -> String {
    LINES_BEFORE
        .lines()
        .map(|line| {
            if changed.contains(&line) {
                format!("{}\n", line.to_uppercase())
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

/// Projeto da rota de mudanças com `linhas.txt` no commit base.
fn frases_project() -> Project {
    let project = changes_project("in_progress", Some("HEAD"));
    write(&project, "linhas.txt", LINES_BEFORE);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "linhas"]);
    let head = git(&project, &["rev-parse", "HEAD"]);
    write(
        &project,
        &format!("{FOLDER}/estado.yml"),
        &format!("id: TASK-01\ntitle: \"Primeira\"\nstatus: in_progress\ndepends_on: []\nbaseline_commit: {head}\nbaseline_dirty: []\n"),
    );
    project
}

fn file_json<'a>(body: &'a serde_json::Value, path: &str) -> &'a serde_json::Value {
    body["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("sem {path} em {body}"))
}

const NOTES: &str = r#"{"linhas.txt":{"@@ -17,4 +17,4 @@":"A última linha muda."},"a.txt":{"@@ -1,4 +1,4 @@":"Frase de outro arquivo."}}"#;

#[test]
fn frases_rota_junta_a_frase_pelo_intervalo_sem_o_contexto() {
    let project = frases_project();
    write(
        &project,
        "linhas.txt",
        &lines_after(&["linha01", "linha20"]),
    );
    write(&project, &format!("{FOLDER}/frases.json"), NOTES);
    let changes = changes_body(&project);
    let file = file_json(&changes, "linhas.txt");
    let hunks = file["hunks"].as_array().unwrap();
    assert_eq!(hunks.len(), 2, "{file}");
    assert!(
        hunks[0].as_str().unwrap().starts_with("@@ -1,4 +1,4 @@\n"),
        "{file}"
    );
    assert!(
        hunks[1]
            .as_str()
            .unwrap()
            .starts_with("@@ -17,4 +17,4 @@ linha16\n"),
        "{file}"
    );
    assert_eq!(
        file["notes"],
        serde_json::json!([null, "A última linha muda."])
    );
}

#[test]
fn frases_trecho_alterado_depois_da_frase_fica_sem_frase() {
    let project = frases_project();
    write(
        &project,
        "linhas.txt",
        &lines_after(&["linha01", "linha18", "linha20"]),
    );
    write(&project, &format!("{FOLDER}/frases.json"), NOTES);
    let changes = changes_body(&project);
    let file = file_json(&changes, "linhas.txt");
    let hunks = file["hunks"].as_array().unwrap();
    assert!(
        hunks[1]
            .as_str()
            .unwrap()
            .starts_with("@@ -15,6 +15,6 @@ linha14\n"),
        "{file}"
    );
    assert_eq!(file["notes"], serde_json::json!([null, null]));
}

#[test]
fn frases_arquivo_ausente_ou_invalido_deixa_todas_nulas() {
    let project = frases_project();
    write(
        &project,
        "linhas.txt",
        &lines_after(&["linha01", "linha20"]),
    );
    let running = start(project.root());
    let notes = || {
        let response = get(running.address, CHANGES);
        assert_status(&response, "200");
        file_json(&body(&response), "linhas.txt")["notes"].clone()
    };
    assert_eq!(notes(), serde_json::json!([null, null]));
    for content in ["{invalido", r#"["lista"]"#] {
        write(&project, &format!("{FOLDER}/frases.json"), content);
        assert_eq!(notes(), serde_json::json!([null, null]), "{content}");
    }
}

fn folder_names(value: &serde_json::Value, field: &str) -> Vec<String> {
    value[field]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn pastas_rota_lista_a_pasta_e_recusa_o_que_sai_da_raiz() {
    let project = reading_project();
    let before = vostok_hashes(&project);
    let running = start(project.root());

    let response = get(running.address, "/api/pastas?caminho=vostok");
    assert_status(&response, "200");
    let value = body(&response);
    assert_eq!(value["caminho"], "vostok");
    assert_eq!(value["harness"], "vostok");
    let folders = folder_names(&value, "pastas");
    assert!(folders.contains(&"config".to_string()), "{response}");
    assert!(folders.contains(&"work".to_string()), "{response}");

    let response = get(running.address, "/api/pastas");
    assert_status(&response, "200");
    assert_eq!(body(&response)["caminho"], "vostok");

    for target in [
        "/api/pastas?caminho=../",
        "/api/pastas?caminho=%2E%2E%2F%2E%2E",
    ] {
        let response = get(running.address, target);
        assert_status(&response, "400");
        assert_eq!(body(&response)["erro"], "caminho fora da raiz do projeto");
    }

    let response = get(running.address, "/api/pastas?caminho=nada");
    assert_status(&response, "400");
    assert_eq!(body(&response)["erro"], "pasta inexistente");

    assert_eq!(vostok_hashes(&project), before);
}

#[cfg(unix)]
#[test]
fn pastas_link_simbolico_para_fora_da_raiz_e_recusado() {
    let project = Project::new();
    let fora = tempfile::TempDir::new().unwrap();
    fs::write(fora.path().join("segredo-externo.txt"), "fora").unwrap();
    let work = project.root().join("vostok/work");
    fs::create_dir_all(&work).unwrap();
    std::os::unix::fs::symlink(fora.path(), work.join("fora")).unwrap();
    let running = start(project.root());

    let response = get(running.address, "/api/pastas?caminho=vostok/work/fora");
    assert_status(&response, "400");
    assert_eq!(body(&response)["erro"], "caminho fora da raiz do projeto");
    assert!(!response.contains("segredo-externo"), "{response}");

    let response = get(running.address, "/api/pastas?caminho=vostok/work");
    assert_status(&response, "200");
    let value = body(&response);
    assert!(!folder_names(&value, "pastas").contains(&"fora".to_string()));
    assert!(!folder_names(&value, "arquivos").contains(&"fora".to_string()));
}

const DECOMPOSITION_EMPTY_ROW: &str = "| - | - | - | - | - | - | - | - | - |";

const DECOMPOSITION_ROWS: &str = "| P-01 | Catálogo | feature | objetivo | fronteira | RP-01 | - | 1 | SPEC-101 |\n| P-02 | Carrinho | feature | objetivo | fronteira | RP-02 | P-01 | 2 | SPEC-102 |\n| P-03 | Sumida | feature | objetivo | fronteira | RP-03 | - | 1 | SPEC-150 |";

const PROJECT_LOOP_LOG: &str = "# Voltas: PRJ-001\n\n| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |\n|---|---|---|---|---|---|---|---|\n| 1 | 2026-12-05T20:00:00Z | validacao-recusada | PRJ-001 | 3f2a9c1b7d4e | 3 | 2 | sim |\n";

const PROJECT_AVAL: &str = "autonomy:\n  desde: clear\n  ate: implemented\n  motivo: \"conduzir o projeto\"\n  data: 2026-12-05T20:00:00Z\n  correlation_hash: abc\n  children_hash: def\n  revogado: null\n";

fn child_spec(
    project: &Project,
    folder: &str,
    file: &str,
    id: &str,
    title: &str,
    status: &str,
    parent: Option<&str>,
) {
    let parent = parent.map_or(String::new(), |parent| format!("parent: {parent}\n"));
    write(
        project,
        &format!("vostok/work/specs/{folder}/{file}"),
        &format!("---\nid: {id}\ntitle: \"{title}\"\nstatus: {status}\n{parent}type: feature\n---\n\n# Spec\n"),
    );
}

/// Dois projetos; o PRJ-001 com duas specs filhas, uma solta, tarefas, decomposição, voltas e aval.
fn project_fixture() -> Project {
    let project = Project::new();
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
    project
        .vostok()
        .args(["project", "new", "Blog"])
        .assert()
        .success();
    child_spec(
        &project,
        "refined",
        "SPEC-101-catalogo.md",
        "SPEC-101",
        "Catálogo",
        "refined",
        Some("PRJ-001"),
    );
    child_spec(
        &project,
        "draft",
        "SPEC-102-carrinho.md",
        "SPEC-102",
        "Carrinho",
        "draft",
        Some("PRJ-001"),
    );
    child_spec(
        &project,
        "draft",
        "SPEC-103-solta.md",
        "SPEC-103",
        "Solta",
        "draft",
        None,
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-101/TASK-01/estado.yml",
        "id: TASK-01\nspec: SPEC-101\nstatus: done\n",
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-101/TASK-02/estado.yml",
        "id: TASK-02\nspec: SPEC-101\nstatus: pending\n",
    );
    let decomposition = "vostok/work/projects/PRJ-001/decomposicao.md";
    let table = read(&project, decomposition).replace(DECOMPOSITION_EMPTY_ROW, DECOMPOSITION_ROWS);
    write(&project, decomposition, &table);
    write(&project, "vostok/work/voltas/PRJ-001.md", PROJECT_LOOP_LOG);
    let state = "vostok/work/projects/PRJ-001/estado.yml";
    let with_aval = read(&project, state).replace("autonomy: null\n", PROJECT_AVAL);
    write(&project, state, &with_aval);
    project
}

#[test]
fn projects_list_returns_the_projects_with_progress() {
    let project = project_fixture();
    let running = start(project.root());

    let response = get(running.address, "/api/projetos");
    assert_status(&response, "200");
    assert!(response.contains("application/json"), "{response}");
    let value = body(&response);
    let projects = value["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 2, "{response}");
    assert_eq!(projects[0]["id"], "PRJ-001");
    assert_eq!(projects[0]["title"], "Loja");
    assert_eq!(projects[0]["status"], "draft");
    assert_eq!(projects[0]["archived"], false);
    assert_eq!(projects[0]["specs_total"], 2);
    assert_eq!(
        projects[0]["by_status"],
        serde_json::json!([{"status": "draft", "count": 1}, {"status": "refined", "count": 1}])
    );
    assert_eq!(projects[0]["tasks_done"], 1);
    assert_eq!(projects[0]["tasks_total"], 2);
    assert_eq!(projects[1]["id"], "PRJ-002");
    assert_eq!(projects[1]["specs_total"], 0);
    assert_eq!(projects[1]["by_status"], serde_json::json!([]));
    assert_eq!(projects[1]["tasks_total"], 0);
}

#[test]
fn projects_detail_returns_brief_children_waves_pendencies_loops_and_aval() {
    let project = project_fixture();
    let running = start(project.root());

    let response = get(running.address, "/api/projetos/PRJ-001");
    assert_status(&response, "200");
    let value = body(&response);
    assert_eq!(value["meta"]["id"], "PRJ-001");
    assert_eq!(value["meta"]["research"], "informados");
    assert_eq!(value["path"], "vostok/work/projects/PRJ-001");
    let brief = value["brief"].as_str().unwrap();
    assert!(brief.starts_with("# PRJ-001: Loja"), "{brief}");
    assert!(!brief.starts_with("---"), "{brief}");

    let children = value["children"].as_array().unwrap();
    let ids: Vec<&str> = children
        .iter()
        .map(|child| child["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["SPEC-101", "SPEC-102"], "{response}");
    assert_eq!(children[0]["status"], "refined");
    assert_eq!(children[0]["tasks_done"], 1);
    assert_eq!(children[0]["tasks_total"], 2);
    assert_eq!(children[1]["status"], "draft");

    let waves = value["waves"].as_array().unwrap();
    assert_eq!(waves.len(), 2, "{response}");
    assert_eq!(waves[0]["wave"], 1);
    let first: Vec<&serde_json::Value> = waves[0]["specs"].as_array().unwrap().iter().collect();
    assert_eq!(first.len(), 2, "{response}");
    assert_eq!(first[0]["proposed"], "P-01");
    assert_eq!(first[0]["spec"], "SPEC-101");
    assert_eq!(first[0]["status"], "refined");
    assert_eq!(first[1]["proposed"], "P-03");
    assert_eq!(first[1]["spec"], "SPEC-150");
    assert_eq!(first[1]["status"], "");
    assert_eq!(waves[1]["wave"], 2);
    assert_eq!(waves[1]["specs"][0]["proposed"], "P-02");

    let pendencies = value["pendencies"].as_array().unwrap();
    assert!(
        pendencies
            .iter()
            .any(|line| line == "SPEC-150 citada em decomposicao.md não foi encontrada"),
        "{response}"
    );

    let loops = value["loops"].as_array().unwrap();
    assert_eq!(loops.len(), 1, "{response}");
    assert_eq!(loops[0]["signal"], "validacao-recusada");

    assert_eq!(value["autonomy"]["ate"], "implemented");
    assert_eq!(value["autonomy"]["revogado"], "");
}

#[test]
fn projects_detail_without_aval_has_null_autonomy() {
    let project = project_fixture();
    let running = start(project.root());

    let response = get(running.address, "/api/projetos/PRJ-002");
    assert_status(&response, "200");
    let value = body(&response);
    assert!(value["autonomy"].is_null(), "{response}");
    for key in ["children", "waves", "pendencies", "loops"] {
        assert_eq!(value[key], serde_json::json!([]), "{key}: {response}");
    }
}

#[test]
fn projects_detail_of_an_unknown_or_invalid_id_is_404() {
    let project = project_fixture();
    let running = start(project.root());

    for target in ["/api/projetos/PRJ-999", "/api/projetos/SPEC-101"] {
        assert_status(&get(running.address, target), "404");
    }
    let response = get(running.address, "/api/projetos/..%2Fspecs");
    let line = response.lines().next().unwrap_or_default();
    assert!(
        line.contains(" 400 ") || line.contains(" 404 "),
        "{response}"
    );
}

#[test]
fn projects_spec_meta_carries_the_parent() {
    let project = project_fixture();
    let running = start(project.root());

    let linked = get(running.address, "/api/specs/SPEC-101");
    assert_status(&linked, "200");
    assert_eq!(body(&linked)["meta"]["parent"], "PRJ-001");
    let loose = get(running.address, "/api/specs/SPEC-103");
    assert_status(&loose, "200");
    assert_eq!(body(&loose)["meta"]["parent"], "");

    let overview = body(&get(running.address, "/api/visao"));
    let parent_of = |id: &str| {
        overview["specs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|spec| spec["meta"]["id"] == id)
            .map(|spec| spec["meta"]["parent"].clone())
    };
    assert_eq!(parent_of("SPEC-101"), Some(serde_json::json!("PRJ-001")));
}

#[test]
fn projects_list_without_projects_is_empty() {
    let project = Project::new();
    let running = start(project.root());

    let response = get(running.address, "/api/projetos");
    assert_status(&response, "200");
    assert_eq!(body(&response), serde_json::json!({"projects": []}));
}

fn cancelled_child(project: &Project, id: &str, title: &str, parent: &str, reason: &str) {
    write(
        project,
        &format!("vostok/work/.archive/{id}/spec.md"),
        &format!(
            "---\nid: {id}\ntitle: \"{title}\"\nstatus: cancelled\ntype: feature\nparent: {parent}\ncancelled_at: 2026-12-06T18:00:00Z\ncancel_reason: \"{reason}\"\n---\n\n# Spec\n"
        ),
    );
    write(
        project,
        &format!("vostok/work/.archive/{id}/tasks/TASK-01/estado.yml"),
        &format!("id: TASK-01\nspec: {id}\nstatus: done\n"),
    );
}

#[test]
fn cancelled_spec_meta_carries_the_status_and_the_reason() {
    let project = Project::new();
    cancelled_child(&project, "SPEC-110", "Relatórios", "", "fora do roadmap");
    let running = start(project.root());

    let response = get(running.address, "/api/specs/SPEC-110");
    assert_status(&response, "200");
    let value = body(&response);
    assert_eq!(value["meta"]["status"], "cancelled", "{response}");
    assert_eq!(value["meta"]["cancel_reason"], "fora do roadmap");
    assert_eq!(value["meta"]["cancelled_at"], "2026-12-06T18:00:00Z");
    assert_eq!(value["archived"], true);

    let response = get(running.address, "/api/visao");
    assert_status(&response, "200");
    let value = body(&response);
    let item = value["archived"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["meta"]["id"] == "SPEC-110")
        .unwrap_or_else(|| panic!("{response}"))
        .clone();
    assert_eq!(item["meta"]["status"], "cancelled");
    assert_eq!(item["tasks_total"], 1);
    assert_eq!(item["tasks_done"], 1);
}

#[test]
fn cancelled_child_is_out_of_the_project_progress_and_listed_with_the_reason() {
    let project = project_fixture();
    cancelled_child(
        &project,
        "SPEC-150",
        "Sumida",
        "PRJ-001",
        "o cliente desistiu",
    );
    let running = start(project.root());

    let response = get(running.address, "/api/projetos/PRJ-001");
    assert_status(&response, "200");
    let value = body(&response);
    let ids: Vec<&str> = value["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|child| child["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["SPEC-101", "SPEC-102"], "{response}");
    assert_eq!(value["tasks_done"], 1, "{response}");
    assert_eq!(value["tasks_total"], 2, "{response}");
    assert!(
        !value["by_status"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["status"] == "cancelled"),
        "{response}"
    );
    assert_eq!(
        value["cancelled"],
        serde_json::json!([{"id": "SPEC-150", "title": "Sumida", "reason": "o cliente desistiu"}])
    );
    let pendencies = value["pendencies"].as_array().unwrap();
    assert!(
        pendencies
            .iter()
            .any(|line| line == "P-03 volta a ficar pendente: SPEC-150 foi cancelada"),
        "{response}"
    );
    assert!(
        !pendencies
            .iter()
            .any(|line| line == "SPEC-150 citada em decomposicao.md não foi encontrada"),
        "{response}"
    );
    let cancelled_wave = value["waves"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|wave| wave["specs"].as_array().unwrap().iter())
        .find(|item| item["spec"] == "SPEC-150")
        .unwrap_or_else(|| panic!("{response}"))
        .clone();
    assert_eq!(cancelled_wave["status"], "cancelled");

    let response = get(running.address, "/api/projetos");
    let value = body(&response);
    let first = &value["projects"][0];
    assert_eq!(first["id"], "PRJ-001");
    assert_eq!(first["specs_total"], 2, "{response}");
    assert_eq!(first["tasks_total"], 2, "{response}");
}

#[test]
fn project_without_cancelled_children_has_an_empty_cancelled_list() {
    let project = project_fixture();
    let running = start(project.root());

    let response = get(running.address, "/api/projetos/PRJ-002");
    assert_status(&response, "200");
    assert_eq!(body(&response)["cancelled"], serde_json::json!([]));
}
