//! O grafo do plano com as histórias (SPEC-115, RF-42 e CT-29).

mod common;

use common::detail_fixture::{run, score};
use common::story_fixture::{project, set_map, six_tasks, valid_criteria, STORIES};
use common::Project;
use serde_json::{json, Value};

fn map_stories(project: &Project) {
    let criteria = valid_criteria(&["CT-01", "CT-03", "CT-05"]);
    set_map(project, &STORIES, &criteria);
    score(project);
}

fn graph(project: &Project, options: &[&str]) -> String {
    let args = [&["plan", "graph", "SPEC-001"], options].concat();
    let (ok, stdout, stderr) = run(project, &args);
    assert!(ok, "{stderr}");
    stdout
}

fn graph_json(project: &Project) -> Value {
    serde_json::from_str(&graph(project, &["--json"])).unwrap()
}

#[test]
fn ct29_graph_text_shows_the_stories() {
    let project = project(&six_tasks());
    let without = graph(&project, &[]);
    assert!(!without.contains("história"), "{without}");
    assert!(!without.contains("Histórias:"), "{without}");
    map_stories(&project);
    let with = graph(&project, &[]);
    let task = "- TASK-01 (onda 1): Tarefa 1; depende de -; fecha depois de -; cobre RF-01, CT-01; história STO-01";
    assert!(with.lines().any(|line| line == task), "{with}");
    let list = "\nHistórias:\n- STO-01: Exportar; tarefas TASK-01, TASK-02; depende de -\n- STO-02: Agendar; tarefas TASK-03, TASK-04; depende de -\n- STO-03: Enviar; tarefas TASK-05, TASK-06; depende de STO-01, STO-02\nArquivos em comum por onda:\n";
    assert!(with.contains(list), "{with}");
}

#[test]
fn ct29_graph_json_shows_the_stories() {
    let project = project(&six_tasks());
    let without = graph_json(&project);
    assert!(without["tarefas"][0].is_object());
    assert!(without.get("historias").is_none());
    assert!(without["tarefas"][0].get("historia").is_none());
    map_stories(&project);
    let with = graph_json(&project);
    assert_eq!(with["tarefas"][4]["historia"], "STO-03");
    let last = json!({
        "id": "STO-03",
        "titulo": "Enviar",
        "tarefas": ["TASK-05", "TASK-06"],
        "depende_de": ["STO-01", "STO-02"],
    });
    assert_eq!(with["historias"][2], last);
}
