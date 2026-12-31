//! O grafo do plano e o próximo passo com as histórias (SPEC-115, RF-42, CT-28 e CT-29).

mod common;

use common::detail_fixture::{run, score};
use common::finalize_light;
use common::story_fixture::{
    created_without_stories, decide, planned_stories, project, remove_story, replan, set_map,
    set_statuses, six_tasks, valid_criteria, STORIES,
};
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

/// Os dois comandos do próximo passo, com o código, a saída e o erro de cada um.
fn next_steps(project: &Project) -> [(i32, String, String); 2] {
    ["spec", "plan"].map(|level| finalize_light::run(project, &[level, "next", "SPEC-001"]))
}

#[track_caller]
fn assert_next(project: &Project, code: i32, lines: &[&str]) {
    for (found, stdout, stderr) in next_steps(project) {
        assert_eq!(found, code, "{stdout}\n{stderr}");
        for expected in lines {
            let has_line = stdout.lines().any(|line| line == *expected);
            assert!(has_line, "falta {expected:?} em:\n{stdout}");
        }
    }
}

const SHOW_TO_USER: &str = "Próximo: mostrar ao usuário a saída de `vostok story show SPEC-001 STO-01` e perguntar se ele aceita ou recusa a história";
const WAVE_SHOW: &str = "Próximo: vostok task wave show SPEC-001";

#[test]
fn ct28_missing_acceptance_stops_at_the_user() {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    set_statuses(
        &project,
        &["TASK-01", "TASK-02", "TASK-05", "TASK-06"],
        "done",
    );
    let both = "Parar: aguardando o aceite de SPEC-001/STO-01, SPEC-001/STO-03";
    assert_next(&project, 4, &[both, SHOW_TO_USER]);
    decide(&project, "STO-03", "accepted");
    let first = "Parar: aguardando o aceite de SPEC-001/STO-01";
    assert_next(&project, 4, &[first, SHOW_TO_USER]);
}

#[test]
fn ct28_free_story_keeps_the_wave_show() {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    assert_next(&project, 0, &[WAVE_SHOW]);
}

#[test]
fn ct28_without_stories_keeps_the_wave_show() {
    let project = created_without_stories();
    replan(&project, 4);
    set_statuses(
        &project,
        &["TASK-01", "TASK-02", "TASK-03", "TASK-04"],
        "done",
    );
    assert_next(&project, 0, &[WAVE_SHOW]);
}

#[test]
fn ct28_missing_story_file_is_named() {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    remove_story(&project, "STO-03");
    for (code, stdout, stderr) in next_steps(&project) {
        assert_eq!(code, 1, "{stdout}");
        assert!(stderr.contains("arquivo de história ausente:"), "{stderr}");
        assert!(stderr.contains("historias/STO-03.yml"), "{stderr}");
    }
}
