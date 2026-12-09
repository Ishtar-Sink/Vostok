//! API do painel com tarefa cancelada (SPEC-119, TASK-05).
#![cfg(feature = "painel")]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use common::Project;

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

fn body(response: &str) -> serde_json::Value {
    let (_, text) = response.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}: {response}"))
}

#[test]
fn cancelled_painel_archived_progress_leaves_cancelled_out() {
    let project = Project::new();
    write(
        &project,
        "vostok/work/.archive/SPEC-050/spec.md",
        "---\nid: SPEC-050\ntitle: \"Antiga\"\nstatus: archived\ntype: feature\n---\n\n# Spec\n",
    );
    write(
        &project,
        "vostok/work/.archive/SPEC-050/tasks/TASK-01/estado.yml",
        "id: TASK-01\nspec: SPEC-050\nstatus: done\n",
    );
    write(
        &project,
        "vostok/work/.archive/SPEC-050/tasks/TASK-02/estado.yml",
        "id: TASK-02\nspec: SPEC-050\nstatus: cancelled\ncancel_reason: \"Fora do escopo\"\n",
    );
    let running = start(project.root());

    let response = get(running.address, "/api/visao");
    assert_status(&response, "200");
    let value = body(&response);
    let item = value["archived"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["meta"]["id"] == "SPEC-050")
        .unwrap_or_else(|| panic!("{response}"));
    assert_eq!(item["tasks_done"], 1, "{response}");
    assert_eq!(item["tasks_total"], 1, "{response}");
}
