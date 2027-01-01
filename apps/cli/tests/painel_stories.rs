//! As histórias na leitura do painel, na visão e na página da spec (SPEC-115, CT-21 e CB-18).
#![cfg(feature = "painel")]

mod common;

use common::cancel_fixture::{cancel, set_state, spec_text};
use common::detail_fixture::write_file;
use common::story_fixture::{
    accepted_story, archive_spec, created_without_stories, ready_story, remove_story, set_statuses,
    story_depends, story_version, write_story,
};
use common::story_panel::{found, get, story, OVERVIEW, SPEC_ROUTE};
use common::Project;
use serde_json::{json, Value};

const SECOND_STORY: [&str; 2] = ["TASK-03", "TASK-04"];

fn first_summary() -> Value {
    json!({
        "id": "STO-01", "title": "Exportar", "state": "ready", "order": 1,
        "done": 2, "total": 2, "depends_on": [], "current": false,
    })
}

/// O item da spec aberta na visão.
#[track_caller]
fn open_spec(project: &Project, id: &str) -> Value {
    let overview = found(project, OVERVIEW);
    let specs = overview["specs"].as_array().unwrap();
    let item = specs.iter().find(|spec| spec["meta"]["id"] == id);
    item.unwrap_or_else(|| panic!("{id} fora da visão")).clone()
}

fn task<'a>(spec: &'a Value, id: &str) -> &'a Value {
    let tasks = spec["tasks"].as_array().unwrap();
    let item = tasks.iter().find(|task| task["id"] == id);
    item.unwrap_or_else(|| panic!("{id} fora das tarefas"))
}

#[test]
fn ct21_overview_lists_the_stories() {
    let project = ready_story();
    let second = json!({
        "id": "STO-02", "title": "Agendar", "state": "planned", "order": 2,
        "done": 0, "total": 2, "depends_on": [], "current": true,
    });
    let stories = open_spec(&project, "SPEC-001")["stories"].clone();
    assert_eq!(stories, json!([first_summary(), second]));

    story_depends(&project, "STO-02", "STO-01");
    let stories = open_spec(&project, "SPEC-001")["stories"].clone();
    assert_eq!(stories[1]["state"], "held");
    assert_eq!(stories[1]["depends_on"], json!(["STO-01"]));
    assert_eq!(stories[1]["current"], false);
}

#[test]
fn ct21_spec_brings_the_whole_story() {
    let project = ready_story();
    let mut expected = first_summary();
    let detail = json!({
        "value": "Baixa",
        "criteria": [{
            "given": "um dado", "when": "uma ação", "then": "um resultado",
            "tests": [{ "id": "CT-01", "evidences": [
                { "task": "TASK-01", "id": "EV-01" },
                { "task": "TASK-02", "id": "EV-01" },
            ] }],
        }],
        "tasks": [
            { "id": "TASK-01", "title": "Tarefa 1", "status": "done", "covers": ["RF-01", "CT-01"], "cancel_reason": "", "executed": "", "problems": "" },
            { "id": "TASK-02", "title": "Tarefa 2", "status": "done", "covers": ["RF-02", "CT-02"], "cancel_reason": "", "executed": "", "problems": "" },
        ],
        "evidences": [
            { "task": "TASK-01", "id": "EV-01", "file": "saida.txt", "title": "saida.txt", "kind": "log", "covers": ["CT-01"], "situation": "accepted" },
            { "task": "TASK-02", "id": "EV-01", "file": "tela.png", "title": "Tela", "kind": "print", "covers": ["CT-01"], "situation": "unseen" },
        ],
        "to_look": [{ "task": "TASK-02", "id": "EV-01", "title": "Tela" }],
        "decisions": [],
        "version": story_version(&project, "STO-01"),
        "blockers": [],
        "resume_phrase": "continue a condução da SPEC-001",
    });
    let fields = detail.as_object().unwrap().clone();
    expected.as_object_mut().unwrap().extend(fields);
    assert_eq!(story(&project, "STO-01"), expected);
}

#[test]
fn ct22_story_task_brings_the_delivery_text() {
    let project = ready_story();
    let text = "<!-- modelo -->\n\n## O que foi executado\n\nA planilha sai pronta.\n\n\
                ## Problemas encontrados\n\nNenhum.\n\n\
                ## Como interpretar as evidências\n\nVeja o log.\n";
    let folder = "vostok/work/tasks/SPEC-001";
    write_file(&project, &format!("{folder}/TASK-01/entrega.md"), text);
    let template = "## O que foi executado\n\n#{TASK_DELIVERED}\n";
    write_file(&project, &format!("{folder}/TASK-02/entrega.md"), template);
    let found = story(&project, "STO-01");
    let texts = |index: usize| {
        let task = &found["tasks"][index];
        json!([task["executed"], task["problems"]])
    };
    assert_eq!(texts(0), json!(["A planilha sai pronta.", "Nenhum."]));
    assert_eq!(texts(1), json!(["", ""]));
}

#[test]
fn ct21_spec_shows_decisions_and_blockers() {
    let item = story(&accepted_story(), "STO-01");
    assert_eq!(item["state"], "accepted");
    let decision = json!({
        "result": "accepted", "at": "2027-01-10T12:00:00Z", "version": "4be1c09a",
        "origin": "chat", "words": "ok", "tasks": [],
    });
    assert_eq!(item["decisions"], json!([decision]));

    let project = ready_story();
    set_statuses(&project, &["TASK-02"], "in_progress");
    let item = story(&project, "STO-01");
    assert_eq!(item["state"], "in_progress");
    assert_eq!((&item["done"], &item["total"]), (&json!(1), &json!(2)));
    let blockers = json!([
        "TASK-02 (in_progress): tarefa aberta",
        "TASK-02 EV-01 tela.png (print, por conferir)",
    ]);
    assert_eq!(item["blockers"], blockers);
}

#[test]
fn ct21_tasks_say_their_story() {
    let project = ready_story();
    set_state(&project, "TASK-04", "story", "");
    for spec in [open_spec(&project, "SPEC-001"), found(&project, SPEC_ROUTE)] {
        assert_eq!(task(&spec, "TASK-01")["story"], "STO-01");
        assert_eq!(task(&spec, "TASK-02")["story"], "STO-01");
        assert_eq!(task(&spec, "TASK-03")["story"], "STO-02");
        assert!(task(&spec, "TASK-04").get("story").is_none());
    }
}

#[test]
fn ct21_cancelled_tasks_do_not_count() {
    let project = ready_story();
    set_statuses(&project, &["TASK-02"], "cancelled");
    let item = story(&project, "STO-01");
    assert_eq!((&item["done"], &item["total"]), (&json!(1), &json!(1)));

    let project = ready_story();
    cancel(&project, &SECOND_STORY, "fora").success();
    let stories = open_spec(&project, "SPEC-001")["stories"].clone();
    let second = &stories[1];
    assert_eq!(second["state"], "cancelled");
    assert_eq!((&second["done"], &second["total"]), (&json!(0), &json!(0)));
    let stories = stories.as_array().unwrap();
    assert!(stories.iter().all(|story| story["current"] == false));
    let tasks = story(&project, "STO-02")["tasks"].clone();
    assert_eq!(tasks[0]["cancel_reason"], "fora");
    assert_eq!(tasks[1]["cancel_reason"], "fora");
}

#[test]
fn ct21_archived_spec_keeps_the_stories() {
    let project = accepted_story();
    set_statuses(&project, &["TASK-04"], "cancelled");
    archive_spec(&project);
    let overview = found(&project, OVERVIEW);
    let spec = found(&project, SPEC_ROUTE);
    assert_eq!(overview["archived"][0]["tasks_done"], 2);
    assert_eq!(overview["archived"][0]["tasks_total"], 3);
    assert_eq!(spec["archived"], true);
    for stories in [&overview["archived"][0]["stories"], &spec["stories"]] {
        assert_eq!(stories.as_array().map(Vec::len), Some(2), "{stories}");
        assert_eq!(stories[0]["id"], "STO-01");
        assert_eq!(stories[0]["state"], "accepted");
        assert_eq!(stories[1]["id"], "STO-02");
        assert_eq!(stories[1]["done"], 0);
        assert_eq!(stories[1]["total"], 1);
    }
}

#[test]
fn ct21_spec_without_stories_has_no_new_field() {
    let project = created_without_stories();
    write_story(&project, "STO-01", "x");
    for path in [OVERVIEW, SPEC_ROUTE] {
        let (status, body) = get(&project, path);
        assert_eq!(status, 200);
        for field in ["\"stories\"", "\"stories_error\"", "\"story\""] {
            assert!(!body.contains(field), "{field} em {path}: {body}");
        }
    }
    let (_, body) = get(&ready_story(), OVERVIEW);
    assert!(body.contains("\"stories\"") && body.contains("\"story\""));
}

/// As duas rotas respondem 200 com as tarefas e o aviso no lugar das histórias.
#[track_caller]
fn told(project: &Project, start: &str) {
    for spec in [open_spec(project, "SPEC-001"), found(project, SPEC_ROUTE)] {
        assert_eq!(spec["tasks"].as_array().map(Vec::len), Some(4));
        assert!(spec.get("stories").is_none());
        let error = spec["stories_error"].as_str().expect("o aviso");
        assert!(error.starts_with(start), "{error}");
        assert!(error.contains("historias/STO-02.yml"), "{error}");
    }
}

#[test]
fn cb18_broken_story_file_is_told() {
    let project = ready_story();
    let other = spec_text(&project).replace("SPEC-001", "SPEC-002");
    write_file(
        &project,
        "vostok/work/specs/refined/SPEC-002-outra.md",
        &other,
    );
    write_file(
        &project,
        "vostok/work/tasks/SPEC-002/TASK-01/estado.yml",
        "id: TASK-01\ntitle: \"Outra\"\nstatus: pending\n",
    );
    let before = open_spec(&project, "SPEC-002");
    write_story(&project, "STO-02", "x");
    told(&project, "arquivo de história ilegível: ");
    assert_eq!(open_spec(&project, "SPEC-002"), before);
}

#[test]
fn cb18_missing_story_file_is_told() {
    let project = ready_story();
    remove_story(&project, "STO-02");
    told(&project, "arquivo de história ausente: ");
}

#[test]
fn cb18_unreadable_evidence_is_told_only_in_the_spec() {
    let project = ready_story();
    let file = "vostok/work/tasks/SPEC-001/TASK-01/verificacao.md";
    std::fs::write(project.root().join(file), [0xff, 0xfe]).unwrap();
    let stories = open_spec(&project, "SPEC-001")["stories"].clone();
    assert_eq!(stories.as_array().map(Vec::len), Some(2));
    let spec = found(&project, SPEC_ROUTE);
    assert!(spec.get("stories").is_none());
    let error = spec["stories_error"].as_str().expect("o aviso");
    let start = "não foi possível ler as evidências de TASK-01";
    assert!(error.starts_with(start), "{error}");
}
