//! `vostok export` de um projeto (SPEC-136, RF-08, CT-17, CB-08 e CB-13).

mod common;

use common::advancing::{criteria, verification, PASSING, RECORD, TESTS_PROOF};
use common::cancel_fixture::snapshot;
use common::detail_fixture::write_file;
use common::Project;
use serde_json::{json, Value};

const PROJECT_DIR: &str = "vostok/work/projects/PRJ-001";
const ARCHIVED_PROJECT_DIR: &str = "vostok/work/.archive/PRJ-001";
const TASKS_DIR: &str = "vostok/work/tasks/SPEC-002";
const STORY: &str = "id: STO-01\norder: 1\ntitle: \"Baixar\"\nvalue: \"Economiza\"\ndepends_on: []\ncriteria:\n  - given: \"um dado\"\n    when: \"uma ação\"\n    then: \"um resultado\"\n    tests: [CT-01]\ndecisions: []\n";

fn write_spec(project: &Project, path: &str, id: &str, status: &str) {
    let text = format!("---\nid: {id}\ntitle: \"Título {id}\"\nstatus: {status}\nparent: PRJ-001\n---\n\n## Objetivo\n\nObjetivo {id}.\n");
    write_file(project, &format!("vostok/work/{path}"), &text);
}

fn write_story_and_task(project: &Project) {
    write_file(project, &format!("{TASKS_DIR}/historias/STO-01.yml"), STORY);
    let state = "id: TASK-01\ntitle: \"Montar\"\nstatus: pending\ndepends_on: []\nstory: STO-01\n";
    for (name, text) in [
        ("estado.yml", state.to_string()),
        ("execucao.md", "### Passos\n\n1. Faça.\n".to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_file(project, &format!("{TASKS_DIR}/TASK-01/{name}"), &text);
    }
}

/// PRJ-001 com uma spec em rascunho, uma planejada, uma arquivada e uma cancelada.
fn with_specs() -> Project {
    let project = Project::new();
    let state = "id: PRJ-001\ntitle: \"Relatórios\"\nstatus: clear\n";
    write_file(&project, &format!("{PROJECT_DIR}/estado.yml"), state);
    let brief = "# Projeto\n\n## Objetivo\n\nGera e envia\nos relatórios.\n";
    write_file(&project, &format!("{PROJECT_DIR}/projeto.md"), brief);
    write_spec(
        &project,
        "specs/draft/SPEC-001-rascunho.md",
        "SPEC-001",
        "draft",
    );
    write_spec(
        &project,
        "specs/refined/SPEC-002-planejada.md",
        "SPEC-002",
        "planned",
    );
    write_spec(
        &project,
        ".archive/SPEC-003/spec.md",
        "SPEC-003",
        "archived",
    );
    write_spec(
        &project,
        "specs/refined/SPEC-004-cancelada.md",
        "SPEC-004",
        "cancelled",
    );
    write_story_and_task(&project);
    project
}

#[track_caller]
fn export(project: &Project, id: &str) -> Value {
    let before = snapshot(project);
    let output = project.vostok().args(["export", id]).assert().success();
    assert_eq!(snapshot(project), before, "o export gravou");
    serde_json::from_slice(&output.get_output().stdout).unwrap()
}

/// Spec sem tarefas, como vem dentro do projeto.
fn empty_spec(id: &str, status: &str) -> Value {
    json!({
        "id": id, "titulo": format!("Título {id}"), "descricao": format!("Objetivo {id}."),
        "estado": status, "projeto": "PRJ-001", "historias": [], "tarefas": [],
    })
}

#[test]
fn ct17_project_carries_every_spec_with_its_status() {
    let project = with_specs();
    let exported = export(&project, "PRJ-001");
    let planned = json!({
        "id": "SPEC-002", "titulo": "Título SPEC-002", "descricao": "Objetivo SPEC-002.",
        "estado": "planned", "projeto": "PRJ-001",
        "historias": [{
            "id": "STO-01", "titulo": "Baixar", "valor": "Economiza", "estado": "planned",
            "tarefas": ["TASK-01"],
        }],
        "tarefas": [{
            "id": "TASK-01", "titulo": "Montar", "descricao": "", "estado": "pending",
            "historia": "STO-01", "onda": 1, "depende_de": [], "entrega": null, "subtarefas": [],
        }],
    });
    let expected = json!({
        "formato": 1, "tipo": "projeto", "id": "PRJ-001", "titulo": "Relatórios",
        "descricao": "Gera e envia os relatórios.", "estado": "clear",
        "specs": [
            empty_spec("SPEC-001", "draft"),
            planned,
            empty_spec("SPEC-003", "archived"),
            empty_spec("SPEC-004", "cancelled"),
        ],
    });
    assert_eq!(exported, expected);

    let alone = export(&project, "SPEC-002");
    assert_eq!(alone["tipo"], "spec");
    assert_eq!(alone["projeto"], "PRJ-001");
}

#[test]
fn ct17_archived_project_still_exports() {
    let project = with_specs();
    let active = export(&project, "PRJ-001");
    assert_eq!(active["specs"].as_array().unwrap().len(), 4);
    let archived = project.root().join(ARCHIVED_PROJECT_DIR);
    std::fs::rename(project.root().join(PROJECT_DIR), archived).unwrap();
    assert_eq!(export(&project, "PRJ-001"), active);

    let refused = project.vostok().args(["export", "PRJ-999"]).assert();
    let output = refused.code(1).get_output().clone();
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("projeto PRJ-999 não encontrado"), "{error}");
}
