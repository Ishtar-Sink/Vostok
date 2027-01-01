//! Pedidos às rotas das histórias no painel, sem servidor nem rede (SPEC-115).

use serde_json::{json, Value};
use vostok::harness::Harness;
use vostok::painel::server::{dispatch, post_route, PostHeaders};
use vostok::painel::{Painel, Reply, Session};

use super::cancel_fixture::snapshot;
use super::Project;

const TOKEN: &str = "segredo";
const PORT: u16 = 4177;
pub const SPEC_ROUTE: &str = "/api/specs/SPEC-001";
pub const OVERVIEW: &str = "/api/visao";

fn panel(project: &Project) -> Painel {
    let root = project.harness();
    Painel::new(&Harness { root }).unwrap()
}

fn session() -> Session {
    Session {
        token: TOKEN.to_string(),
        port: PORT,
    }
}

/// Cabeçalhos da página do próprio painel.
pub fn trusted() -> PostHeaders {
    PostHeaders {
        host: Some(format!("127.0.0.1:{PORT}")),
        origin: Some(format!("http://127.0.0.1:{PORT}")),
        token: Some(TOKEN.to_string()),
    }
}

/// Imprime o pedido, o status e o corpo: é o que vira a evidência da tarefa.
fn shown(request: &str, reply: Reply) -> (u16, String) {
    let body = String::from_utf8(reply.body).unwrap();
    println!("\n{request}\nstatus {}\n{body}", reply.status);
    (reply.status, body)
}

pub fn get(project: &Project, path: &str) -> (u16, String) {
    let reply = dispatch(&panel(project), &session(), "GET", path);
    shown(&format!("GET {path}"), reply)
}

pub fn post(project: &Project, path: &str, headers: &PostHeaders, body: &str) -> (u16, String) {
    let painel = panel(project);
    let reply = post_route(&painel, &session(), path, headers, body.as_bytes());
    shown(&format!("POST {path}\n{body}"), reply)
}

/// Corpo de uma resposta 200.
#[track_caller]
pub fn found(project: &Project, path: &str) -> Value {
    let (status, body) = get(project, path);
    assert_eq!(status, 200, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

/// O item da história na página da spec.
#[track_caller]
pub fn story(project: &Project, id: &str) -> Value {
    let spec = found(project, SPEC_ROUTE);
    let stories = spec["stories"]
        .as_array()
        .expect("a spec traz as histórias");
    let item = stories.iter().find(|story| story["id"] == id);
    item.unwrap_or_else(|| panic!("{id} fora da spec")).clone()
}

pub fn action(id: &str, name: &str) -> String {
    format!("{SPEC_ROUTE}/historias/{id}/{name}")
}

pub fn accept_body(version: &str) -> String {
    json!({ "versao": version }).to_string()
}

pub fn reject_body(version: &str, reason: &str, tasks: &[&str]) -> String {
    json!({ "versao": version, "motivo": reason, "tarefas": tasks }).to_string()
}

#[track_caller]
pub fn decided(project: &Project, path: &str, body: &str) -> Value {
    let (status, body) = post(project, path, &trusted(), body);
    assert_eq!(status, 200, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

/// O pedido é recusado com o status e a mensagem, e nenhum arquivo muda.
#[track_caller]
pub fn refused(project: &Project, path: &str, body: &str, (status, message): (u16, &str)) {
    let before = snapshot(project);
    let (got, text) = post(project, path, &trusted(), body);
    assert_eq!(got, status, "{path}: {text}");
    assert!(text.contains(message), "{message}\n{text}");
    assert!(snapshot(project) == before, "{path} mudou algum arquivo");
}
