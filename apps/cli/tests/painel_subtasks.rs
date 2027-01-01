//! As subtarefas na API do painel, sem servidor nem rede (SPEC-116, CT-25).
#![cfg(feature = "painel")]

mod common;

use common::detail_fixture::write_file;
use common::Project;
use serde_json::{json, Value};
use vostok::commands::subtask::store::{self, Status};
use vostok::harness::Harness;
use vostok::painel::Painel;

const TASKS: &str = "vostok/work/tasks";
const FIRST_TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const QUICK_TASK: &str = "vostok/work/tasks/QT-001";
const FIRST_DETAIL: &str = "/api/tarefas/SPEC-001/TASK-01";
const OVERVIEW: &str = "/api/visao";
const STEPS: &str = "### Passos\n\n1. Um.\n   - detalhe\n2. Dois.\n3. Três.\n";
const FIRST_ITEM: &str = "- SUB-01: Recusa o vazio\n  - Descrição: Avisa o campo vazio.\n  - Teste: `cargo test vazio`\n  - Arquivos do teste: `tests/a.rs`\n  - Passos: 1\n";
const OTHER_ITEMS: &str = "- SUB-02: Aceita o cheio\n  - Descrição: Aceita o campo cheio.\n  - Teste: `cargo test cheio`\n  - Arquivos do teste: `tests/a.rs`\n  - Passos: 2\n- SUB-03: Texto\n  - Prova: `grep -q x a.txt`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";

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

/// Corpo de uma resposta 200.
#[track_caller]
fn found(project: &Project, path: &str) -> Value {
    let (status, body) = get(&painel(project), path);
    assert_eq!(status, 200, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

/// O primeiro objeto com aquele `id`, em qualquer nível da resposta.
fn summary_of<'a>(value: &'a Value, id: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) if map.get("id").is_some_and(|found| found == id) => Some(value),
        Value::Object(map) => map.values().find_map(|inner| summary_of(inner, id)),
        Value::Array(items) => items.iter().find_map(|inner| summary_of(inner, id)),
        _ => None,
    }
}

#[track_caller]
fn summary(project: &Project, path: &str, id: &str) -> Value {
    let body = found(project, path);
    let summary = summary_of(&body, id);
    summary
        .unwrap_or_else(|| panic!("{id} fora de {path}"))
        .clone()
}

fn with_list(items: &str) -> String {
    format!("{STEPS}\n### Subtarefas\n\n{items}")
}

fn state(id: &str, extra: &str) -> String {
    format!("id: {id}\ntitle: \"Tarefa {id}\"\nstatus: in_progress\n{extra}")
}

fn write_task(project: &Project, folder: &str, state: &str, execution: &str) {
    write_file(project, &format!("{folder}/estado.yml"), state);
    write_file(project, &format!("{folder}/execucao.md"), execution);
}

fn scene() -> Project {
    let project = Project::new();
    write_file(
        &project,
        "vostok/work/specs/refined/SPEC-001-x.md",
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: planned\n---\n\n# X\n",
    );
    let list = with_list(&format!("{FIRST_ITEM}{OTHER_ITEMS}"));
    write_task(&project, FIRST_TASK, &state("TASK-01", ""), &list);
    let second = format!("{TASKS}/SPEC-001/TASK-02");
    write_task(&project, &second, &state("TASK-02", ""), STEPS);

    let folder = project.root().join(FIRST_TASK);
    let mut items = store::load(&folder).unwrap();
    let done = &mut items[0].record;
    done.status = Status::Done;
    done.before_exit = Some(101);
    done.after_exit = Some(0);
    done.test_changed = true;
    done.before_at = Some("2027-01-01T10:00:00Z".to_string());
    done.after_at = Some("2027-01-01T10:20:00Z".to_string());
    done.delivery = Some("O campo vazio é recusado com \"aviso\".".to_string());
    let red = &mut items[1].record;
    red.status = Status::Red;
    red.before_exit = Some(101);
    red.before_at = Some("2027-01-01T10:30:00Z".to_string());
    store::save(&folder, &items).unwrap();
    project
}

/// Confere que a tarefa quebrada responde nas duas rotas, só sem o campo.
#[track_caller]
fn assert_only_the_field_is_missing(project: &Project) {
    let detail = found(project, FIRST_DETAIL);
    assert_eq!(detail["state"]["title"], "Tarefa TASK-01");
    assert_eq!(detail.get("subtasks"), None);
    let overview = summary(project, OVERVIEW, "TASK-01");
    assert_eq!(overview["title"], "Tarefa TASK-01");
    assert_eq!(overview.get("subtasks"), None);
}

#[test]
fn ct25_detail_brings_the_list() {
    let detail = found(&scene(), FIRST_DETAIL);
    let expected = json!({
        "done": 1,
        "total": 3,
        "current": "SUB-02",
        "items": [
            {
                "id": "SUB-01", "title": "Recusa o vazio", "description": "Avisa o campo vazio.",
                "kind": "teste", "status": "done", "stage": null, "command": "cargo test vazio",
                "steps": ["Um.\n- detalhe"], "before_exit": 101, "after_exit": 0,
                "test_changed": true, "reason": null,
                "delivery": "O campo vazio é recusado com \"aviso\".",
                "started_at": "2027-01-01T10:00:00Z", "done_at": "2027-01-01T10:20:00Z"
            },
            {
                "id": "SUB-02", "title": "Aceita o cheio", "description": "Aceita o campo cheio.",
                "kind": "teste", "status": "in_progress", "stage": "codigo",
                "command": "cargo test cheio", "steps": ["Dois."], "before_exit": 101,
                "after_exit": null, "test_changed": false, "reason": null, "delivery": null,
                "started_at": "2027-01-01T10:30:00Z", "done_at": null
            },
            {
                "id": "SUB-03", "title": "Texto", "description": "", "kind": "prova",
                "status": "pending", "stage": null, "command": "grep -q x a.txt",
                "steps": ["Três."], "before_exit": null, "after_exit": null,
                "test_changed": false, "reason": "texto, sem teste possível", "delivery": null,
                "started_at": null, "done_at": null
            }
        ]
    });
    assert_eq!(detail["subtasks"], expected);
}

/// O resumo com os três itens, cada um no status dado.
fn brief_list(done: usize, statuses: [&str; 3]) -> Value {
    let titles = ["Recusa o vazio", "Aceita o cheio", "Texto"];
    let items: Vec<Value> = titles
        .iter()
        .zip(statuses)
        .enumerate()
        .map(|(index, (title, status))| {
            let id = format!("SUB-{:02}", index + 1);
            json!({"id": id, "title": title, "status": status})
        })
        .collect();
    json!({"done": done, "total": 3, "items": items})
}

#[test]
fn ct25_summaries_bring_the_list() {
    let project = scene();
    let expected = brief_list(1, ["done", "in_progress", "pending"]);
    for path in [OVERVIEW, "/api/specs/SPEC-001"] {
        let task = summary(&project, path, "TASK-01");
        assert_eq!(task["subtasks"], expected, "{path}");
    }
}

#[test]
fn ct25_task_without_subtasks_has_no_field() {
    let project = scene();
    for path in [OVERVIEW, "/api/specs/SPEC-001"] {
        let with = summary(&project, path, "TASK-01");
        assert!(with.get("subtasks").is_some(), "{path}: {with}");
        let without = summary(&project, path, "TASK-02");
        assert_eq!(without["title"], "Tarefa TASK-02", "{path}");
        assert_eq!(without.get("subtasks"), None, "{path}");
    }
    let detail = found(&project, "/api/tarefas/SPEC-001/TASK-02");
    assert_eq!(detail["state"]["title"], "Tarefa TASK-02");
    assert_eq!(detail.get("subtasks"), None);
}

#[test]
fn ct25_quick_task_brings_the_subtasks() {
    let project = scene();
    let list = with_list(&format!("{FIRST_ITEM}{OTHER_ITEMS}"));
    write_task(
        &project,
        QUICK_TASK,
        &state("QT-001", "kind: quick\n"),
        &list,
    );
    let folder = project.root().join(QUICK_TASK);
    let mut items = store::load(&folder).unwrap();
    for item in &mut items {
        item.record.status = Status::Done;
    }
    store::save(&folder, &items).unwrap();

    let detail = found(&project, "/api/tarefas/QT-001");
    assert_eq!(detail["subtasks"]["done"], 3);
    assert_eq!(detail["subtasks"].get("current"), Some(&Value::Null));
    let overview = found(&project, OVERVIEW);
    let progress = &overview["avulsas"][0]["progress"];
    assert_eq!(progress["subtasks"], brief_list(3, ["done"; 3]));
    for index in 0..3 {
        let item = &detail["subtasks"]["items"][index];
        assert_eq!(item.get("delivery"), Some(&Value::Null), "{item}");
    }
}

/// Status e etapa de cada subtarefa no detalhe, e os mesmos status no resumo.
#[track_caller]
fn assert_statuses(project: &Project, statuses: [&str; 3], stages: [Option<&str>; 3]) {
    let detail = found(project, FIRST_DETAIL);
    for index in 0..3 {
        let item = &detail["subtasks"]["items"][index];
        assert_eq!(item["status"], statuses[index], "{item}");
        assert_eq!(item.get("stage"), Some(&json!(stages[index])), "{item}");
    }
    let done = statuses.iter().filter(|status| **status == "done").count();
    for path in [OVERVIEW, "/api/specs/SPEC-001"] {
        let task = summary(project, path, "TASK-01");
        assert_eq!(task["subtasks"], brief_list(done, statuses), "{path}");
    }
}

#[test]
fn ct12_status_follows_the_task() {
    let cases = [
        ("blocked", "blocked", "pending", Some("codigo")),
        ("cancelled", "cancelled", "cancelled", None),
        ("approved", "pending", "pending", None),
    ];
    for (task, second, third, stage) in cases {
        let project = scene();
        let path = project.root().join(FIRST_TASK).join("estado.yml");
        let state = std::fs::read_to_string(&path).unwrap();
        let changed = state.replace("status: in_progress\n", &format!("status: {task}\n"));
        assert_ne!(changed, state, "{state}");
        std::fs::write(&path, changed).unwrap();
        assert_statuses(&project, ["done", second, third], [None, stage, None]);
    }
}

#[test]
fn ct12_first_open_subtask_waits_for_the_test() {
    let project = scene();
    let list = with_list(&format!("{FIRST_ITEM}{OTHER_ITEMS}"));
    write_task(&project, FIRST_TASK, &state("TASK-01", ""), &list);
    assert_statuses(
        &project,
        ["in_progress", "pending", "pending"],
        [Some("teste"), None, None],
    );
}

#[test]
fn ct25_unreadable_task_omits_the_field() {
    let project = scene();
    assert!(found(&project, FIRST_DETAIL).get("subtasks").is_some());
    let broken = state("TASK-01", "subtasks: nada\n");
    write_file(&project, &format!("{FIRST_TASK}/estado.yml"), &broken);
    assert_only_the_field_is_missing(&project);

    let project = scene();
    let short = with_list(FIRST_ITEM);
    write_file(&project, &format!("{FIRST_TASK}/execucao.md"), &short);
    assert_only_the_field_is_missing(&project);
}
