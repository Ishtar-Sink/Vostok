//! O status de cada subtarefa segue a tarefa e a ordem da lista, igual em toda saída (SPEC-136,
//! RF-03, RF-04, CT-03 e CT-04).

mod common;
mod quick_fixture;

use common::advancing::{criteria, state_of, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, exits};
use serde_json::Value;
use vostok::commands::subtask::store::{self, Status};

const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const STEPS: &str = "### Passos\n\n1. Passo 1.\n2. Passo 2.\n3. Passo 3.\n";

/// TASK-01 em execução, com três passos e uma subtarefa para cada um.
fn scene() -> Project {
    let project = Project::new();
    let list: String = (1..=3)
        .map(|n| format!("- SUB-0{n}: Parte {n}\n  - Descrição: Entrega a parte {n}.\n  - Teste: `true {n}`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: {n}\n"))
        .collect();
    let execution = format!("{STEPS}\n### Subtarefas\n\n{list}");
    for (name, text) in [
        ("estado.yml", state_of("TASK-01", "in_progress")),
        ("execucao.md", execution),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_file(&project, &format!("{FOLDER}/{name}"), &text);
    }
    project
}

/// SUB-01 pronta e SUB-02 com a falha confirmada.
fn half_done() -> Project {
    let project = scene();
    let folder = project.root().join(FOLDER);
    let mut items = store::load(&folder).unwrap();
    for (item, status) in items.iter_mut().zip([Status::Done, Status::Red]) {
        item.record.status = status;
        item.record.before_exit = Some(101);
    }
    store::save(&folder, &items).unwrap();
    project
}

fn set_task_status(project: &Project, status: &str) {
    let path = project.root().join(FOLDER).join("estado.yml");
    let state = std::fs::read_to_string(path).unwrap();
    let current = state
        .lines()
        .find(|line| line.starts_with("status: "))
        .unwrap();
    let changed = state.replacen(
        &format!("\n{current}\n"),
        &format!("\nstatus: {status}\n"),
        1,
    );
    write_file(project, &format!("{FOLDER}/estado.yml"), &changed);
}

#[track_caller]
fn show(project: &Project, extra: &[&str]) -> String {
    let mut args = vec!["task", "subtask", "show", "SPEC-001", "TASK-01"];
    args.extend_from_slice(extra);
    exits(project, &args, 0).0
}

#[track_caller]
fn shown(project: &Project) -> Vec<Value> {
    let json: Value = serde_json::from_str(&show(project, &["--json"])).unwrap();
    json["subtarefas"].as_array().unwrap().clone()
}

/// `(estado, etapa)` de cada subtarefa, na ordem da lista.
#[track_caller]
fn assert_statuses(project: &Project, expected: [(&str, Option<&str>); 3]) {
    let items = shown(project);
    let found: Vec<(&str, Option<&str>)> = items
        .iter()
        .map(|item| (item["estado"].as_str().unwrap(), item["etapa"].as_str()))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn ct03_status_follows_the_task_and_the_position() {
    let untouched = scene();
    let pending = ("pending", None);
    assert_statuses(
        &untouched,
        [("in_progress", Some("teste")), pending, pending],
    );

    let project = half_done();
    let done = ("done", None);
    let cancelled = ("cancelled", None);
    let cases = [
        (
            "in_progress",
            [done, ("in_progress", Some("codigo")), pending],
        ),
        ("blocked", [done, ("blocked", Some("codigo")), pending]),
        ("cancelled", [done, cancelled, cancelled]),
        ("pending", [done, pending, pending]),
        ("approved", [done, pending, pending]),
        ("queued", [done, pending, pending]),
        ("executed", [done, pending, pending]),
        ("validating", [done, pending, pending]),
        ("awaiting_review", [done, pending, pending]),
        ("done", [done, pending, pending]),
    ];
    for (status, expected) in cases {
        set_task_status(&project, status);
        println!("tarefa {status}");
        assert_statuses(&project, expected);
    }
}

#[track_caller]
fn session_text(project: &Project) -> String {
    let input = r#"{"session_id":"s","hook_event_name":"SessionStart","source":"compact"}"#;
    let mut command = project.vostok();
    command.args(["hook", "session-start"]).write_stdin(input);
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8(output.stdout).unwrap()
}

#[track_caller]
fn assert_same(project: &Project, label: &str, code: &str) {
    assert_has(
        &show(project, &[]),
        &format!("| SUB-02 | Parte 2 | {label} |"),
    );
    let second = &shown(project)[1];
    assert_eq!(second["estado"], code);
    assert_eq!(second["descricao"], "Entrega a parte 2.");
}

#[test]
fn ct04_terminal_session_and_json_use_the_same_status() {
    let project = half_done();
    assert_same(&project, "em execução", "in_progress");
    assert_has(&session_text(&project), "próxima SUB-02 (em execução)");
    set_task_status(&project, "blocked");
    assert_same(&project, "bloqueada", "blocked");
    set_task_status(&project, "cancelled");
    assert_same(&project, "cancelada", "cancelled");
}
