//! A tarefa avulsa na API do painel, sem servidor nem rede (SPEC-108, TASK-07).
#![cfg(feature = "painel")]

mod common;

use common::detail_fixture::write_file;
use common::Project;
use serde_json::{json, Value};
use vostok::harness::Harness;
use vostok::painel::Painel;

const TASKS: &str = "vostok/work/tasks";

fn painel(project: &Project) -> Painel {
    Painel::new(&Harness {
        root: project.harness(),
    })
    .unwrap()
}

/// Imprime o pedido, o status e o corpo: é o que vira a evidência da tarefa.
fn get(painel: &Painel, path: &str) -> (u16, String) {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let (status, body) = match vostok::painel::read::route(painel, &parts, "") {
        Some(reply) => (reply.status, String::from_utf8(reply.body).unwrap()),
        None => (404, String::new()),
    };
    println!("\nGET {path}\nstatus {status}\n{body}");
    (status, body)
}

fn parsed(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

/// Corpo de uma resposta 200.
#[track_caller]
fn found(painel: &Painel, path: &str) -> String {
    let (status, body) = get(painel, path);
    assert_eq!(status, 200, "{path}: {body}");
    body
}

fn write_quick(project: &Project, folder: &str, id: &str, status: &str, extra: &str) {
    let state = format!(
        "id: {id}\nkind: quick\ntitle: \"Avulsa {id}\"\nstatus: {status}\ndepends_on: []\n{extra}"
    );
    write_file(project, &format!("{folder}/estado.yml"), &state);
    let change = "### Mudar\n\n- `a.txt` (alterar): muda.\n";
    write_file(project, &format!("{folder}/execucao.md"), change);
    for name in [
        "verificacao",
        "criterios",
        "executivo",
        "tecnico",
        "registro",
    ] {
        write_file(
            project,
            &format!("{folder}/{name}.md"),
            &format!("Texto de {name}.\n"),
        );
    }
}

fn spec_only() -> Project {
    let project = Project::new();
    write_file(
        &project,
        "vostok/work/specs/refined/SPEC-001-x.md",
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: planned\n---\n\n# X\n",
    );
    write_file(
        &project,
        &format!("{TASKS}/SPEC-001/TASK-01/estado.yml"),
        "id: TASK-01\ntitle: \"T\"\nstatus: pending\n",
    );
    project
}

fn scene() -> Project {
    let project = spec_only();
    for (id, status, extra) in [
        ("QT-001", "in_progress", ""),
        ("QT-002", "promoted", "promoted_to: SPEC-002\n"),
        ("QT-004", "pending", ""),
    ] {
        write_quick(&project, &format!("{TASKS}/{id}"), id, status, extra);
    }
    project
}

/// A QT-003 como a finalização a deixa: sem `spec.md`.
fn archive_quick(project: &Project) {
    let folder = "vostok/work/.archive/QT-003/tasks/QT-003";
    write_quick(project, folder, "QT-003", "done", "");
}

fn ids(list: &Value) -> Vec<&str> {
    let items = list.as_array().unwrap();
    items
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect()
}

#[test]
fn overview_lists_the_quick_tasks() {
    let project = scene();
    let overview = parsed(&found(&painel(&project), "/api/visao"));
    let quick = &overview["avulsas"];
    assert_eq!(ids(quick), ["QT-001", "QT-002", "QT-004"]);
    let first = &quick[0];
    assert_eq!(first["title"], "Avulsa QT-001");
    assert_eq!(first["status"], "in_progress");
    assert_eq!(first["promoted_to"], Value::Null);
    assert_eq!(first["archived"], false);
    assert_eq!(first["progress"]["id"], "QT-001");
    assert_eq!(first["progress"]["status"], "in_progress");
    assert_eq!(first["progress"]["wave"], "");
    assert_eq!(quick[1]["status"], "promoted");
    assert_eq!(quick[1]["promoted_to"], "SPEC-002");
}

#[test]
fn overview_without_quick_tasks_has_an_empty_list() {
    let project = spec_only();
    let overview = parsed(&found(&painel(&project), "/api/visao"));
    assert_eq!(overview["avulsas"], json!([]));
}

#[test]
fn quick_task_opens_without_a_spec() {
    let project = scene();
    let body = found(&painel(&project), "/api/tarefas/QT-001");
    assert!(
        body.starts_with("{\"spec\":null,\"archived\":false,"),
        "{body}"
    );
    let task = parsed(&body);
    assert_eq!(task["state"]["id"], "QT-001");
    assert_eq!(task["state"]["kind"], "quick");
    assert_eq!(task["state"]["wave"], "");
    let execution = task["files"]["execucao"].as_str().unwrap();
    assert!(execution.contains("a.txt"), "{execution}");
}

#[test]
fn quick_task_changes_are_served() {
    let project = scene();
    let changes = parsed(&found(&painel(&project), "/api/tarefas/QT-004/mudancas"));
    assert_eq!(changes["reason"], "nao_iniciada");
}

#[test]
fn archived_quick_task_is_listed_and_opens() {
    let project = scene();
    archive_quick(&project);
    let painel = painel(&project);
    let overview = parsed(&found(&painel, "/api/visao"));
    let quick = &overview["avulsas"];
    assert_eq!(ids(quick), ["QT-001", "QT-002", "QT-003", "QT-004"]);
    assert_eq!(quick[2]["status"], "done");
    assert_eq!(quick[2]["archived"], true);
    let body = found(&painel, "/api/tarefas/QT-003");
    assert!(
        body.starts_with("{\"spec\":null,\"archived\":true,"),
        "{body}"
    );
    let changes = parsed(&found(&painel, "/api/tarefas/QT-003/mudancas"));
    assert_eq!(changes["reason"], "nao_gravada");
}

#[test]
fn quick_id_never_shows_as_a_spec() {
    let project = scene();
    archive_quick(&project);
    let painel = painel(&project);
    let overview = parsed(&found(&painel, "/api/visao"));
    assert_eq!(overview["avulsas"].as_array().unwrap().len(), 4);
    let specs: Vec<&Value> = overview["specs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|spec| &spec["meta"]["id"])
        .collect();
    assert_eq!(specs, ["SPEC-001"]);
    assert_eq!(overview["archived"], json!([]));
    assert!(!overview["activity"].to_string().contains("QT-"));
    for path in ["/api/specs/QT-001", "/api/specs/QT-003"] {
        assert_eq!(get(&painel, path).0, 404, "{path}");
    }
    assert_eq!(parsed(&found(&painel, "/api/documentos")), json!([]));
    let queue = found(&painel, "/api/conferencia");
    assert!(!queue.contains("QT-"), "{queue}");
}

#[test]
fn quick_routes_refuse_other_ids() {
    let project = scene();
    let painel = painel(&project);
    found(&painel, "/api/tarefas/QT-001");
    for path in [
        "/api/tarefas/QT-999",
        "/api/tarefas/SPEC-001",
        "/api/tarefas/QT-001/QT-001",
        "/api/tarefas/QT-001/TASK-01",
        "/api/tarefas/SPEC-001/QT-001",
    ] {
        assert_eq!(get(&painel, path).0, 404, "{path}");
    }
}
