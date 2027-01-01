//! `vostok export` de uma spec ou tarefa avulsa (SPEC-136, RF-08, CT-10 e CT-11).

mod common;
mod quick_fixture;

use common::advancing::{criteria, verification, PASSING, RECORD, TESTS_PROOF};
use common::cancel_fixture::snapshot;
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, exits, quick_project};
use serde_json::{json, Value};
use vostok::commands::subtask::store::{self, Status};

const TASKS: &str = "vostok/work/tasks";
const ARCHIVE: &str = "vostok/work/.archive";
const FIRST_TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const HEAD: &str =
    "### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Um.\n2. Dois.\n3. Três.\n";
const SUBTASKS: &str = "\n### Subtarefas\n\n- SUB-01: Recusa o vazio\n  - Descrição: Recusa.\n  - Teste: `. ./um.sh`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: 1\n- SUB-02: Aceita o cheio\n  - Descrição: Aceita.\n  - Teste: `. ./dois.sh`\n  - Arquivos do teste: `tests/dois.rs`\n  - Passos: 2\n- SUB-03: Texto da ajuda\n  - Descrição: Explica.\n  - Prova: `. ./tres.sh`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";
const STORY: &str = "id: STO-01\norder: 1\ntitle: \"Baixar a planilha\"\nvalue: \"Economiza a cópia manual\"\ndepends_on: []\ncriteria:\n  - given: \"um dado\"\n    when: \"uma ação\"\n    then: \"um resultado\"\n    tests: [CT-01]\ndecisions: []\n";
const DELIVERY_FILE: &str = "O relatório sai numa planilha.\n";
const SUB_DELIVERY: &str = "Recusa o ID vazio.";

/// Tarefa em pasta com os campos do estado além do `id`.
fn write_task(project: &Project, folder: &str, id: &str, fields: &str, execution: &str) {
    for (name, text) in [
        ("estado.yml", format!("id: {id}\n{fields}")),
        ("execucao.md", execution.to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_file(project, &format!("{folder}/{name}"), &text);
    }
}

fn spec_file(id: &str, title: &str, objective: &str) -> String {
    format!("---\nid: {id}\ntitle: \"{title}\"\nstatus: planned\ntype: feature\n---\n\n## Objetivo\n\n{objective}\n\nOutro parágrafo.\n")
}

fn write_spec(project: &Project, id: &str, title: &str, objective: &str) {
    write_file(
        project,
        &format!("vostok/work/specs/refined/{id}-exemplo.md"),
        &spec_file(id, title, objective),
    );
}

/// SPEC-001 com história, duas tarefas e a primeira subtarefa concluída.
fn with_stories(project: &Project) {
    write_spec(
        project,
        "SPEC-001",
        "Exportar o relatório",
        "O relatório do mês\nsai numa planilha.",
    );
    write_file(
        project,
        &format!("{TASKS}/SPEC-001/historias/STO-01.yml"),
        STORY,
    );
    write_task(
        project,
        FIRST_TASK,
        "TASK-01",
        "title: \"Montar a planilha\"\ndescription: \"Junta os números.\"\nstatus: in_progress\ndepends_on: []\nstory: STO-01\nwave: 1\n",
        &format!("{HEAD}{SUBTASKS}"),
    );
    write_file(project, &format!("{FIRST_TASK}/entrega.md"), DELIVERY_FILE);
    write_task(
        project,
        &format!("{TASKS}/SPEC-001/TASK-02"),
        "TASK-02",
        "title: \"Enviar\"\nstatus: pending\ndepends_on: [TASK-01]\n",
        HEAD,
    );
    let folder = project.root().join(FIRST_TASK);
    let mut items = store::load(&folder).unwrap();
    items[0].record.status = Status::Done;
    items[0].record.delivery = Some(SUB_DELIVERY.to_string());
    store::save(&folder, &items).unwrap();
}

/// Roda o `export`, exige que nada mude no disco e devolve o JSON.
#[track_caller]
fn export(project: &Project, id: &str) -> Value {
    let before = snapshot(project);
    let text = exits(project, &["export", id], 0).0;
    assert_eq!(snapshot(project), before, "o export gravou");
    serde_json::from_str(&text).unwrap()
}

/// O erro do `export`, que não imprime JSON nem grava.
#[track_caller]
fn refused(project: &Project, id: &str) -> String {
    let before = snapshot(project);
    let (stdout, stderr) = exits(project, &["export", id], 1);
    assert_eq!(stdout, "");
    assert_eq!(snapshot(project), before, "o export gravou");
    stderr
}

fn plain_task(id: &str, title: &str, status: &str) -> Value {
    json!({
        "id": id, "titulo": title, "descricao": "", "estado": status, "historia": null,
        "onda": 1, "depende_de": [], "entrega": null, "subtarefas": [],
    })
}

#[test]
fn ct10_spec_with_stories_follows_the_contract() {
    let project = Project::new();
    with_stories(&project);
    let show = ["task", "subtask", "show", "SPEC-001", "TASK-01", "--json"];
    let shown: Value = serde_json::from_str(&exits(&project, &show, 0).0).unwrap();
    let subtasks = shown["subtarefas"].clone();
    assert_eq!(subtasks[0]["estado"], "done");
    assert_eq!(subtasks[0]["entrega"], SUB_DELIVERY);

    let expected = json!({
        "formato": 1,
        "tipo": "spec",
        "id": "SPEC-001",
        "titulo": "Exportar o relatório",
        "descricao": "O relatório do mês sai numa planilha.",
        "estado": "planned",
        "projeto": null,
        "historias": [{
            "id": "STO-01", "titulo": "Baixar a planilha", "valor": "Economiza a cópia manual",
            "estado": "in_progress", "tarefas": ["TASK-01"],
        }],
        "tarefas": [
            {
                "id": "TASK-01", "titulo": "Montar a planilha", "descricao": "Junta os números.",
                "estado": "in_progress", "historia": "STO-01", "onda": 1, "depende_de": [],
                "entrega": DELIVERY_FILE, "subtarefas": subtasks,
            },
            {
                "id": "TASK-02", "titulo": "Enviar", "descricao": "", "estado": "pending",
                "historia": null, "onda": 2, "depende_de": ["TASK-01"], "entrega": null,
                "subtarefas": [],
            },
        ],
    });
    assert_eq!(export(&project, "SPEC-001"), expected);
}

#[test]
fn ct10_spec_without_stories_tasks_or_archived() {
    let project = Project::new();
    let fields = "title: \"Só\"\nstatus: pending\ndepends_on: []\n";
    write_spec(&project, "SPEC-002", "Sem histórias", "Dois.");
    write_task(
        &project,
        &format!("{TASKS}/SPEC-002/TASK-01"),
        "TASK-01",
        fields,
        HEAD,
    );
    write_spec(&project, "SPEC-003", "Sem tarefas", "Três.");
    write_file(
        &project,
        &format!("{ARCHIVE}/SPEC-004/spec.md"),
        &spec_file("SPEC-004", "Arquivada", "Quatro."),
    );
    let archived = format!("{ARCHIVE}/SPEC-004/tasks/TASK-01");
    write_task(&project, &archived, "TASK-01", fields, HEAD);

    let without_stories = export(&project, "SPEC-002");
    assert_eq!(without_stories["historias"], json!([]));
    assert_eq!(
        without_stories["tarefas"],
        json!([plain_task("TASK-01", "Só", "pending")])
    );
    let without_tasks = export(&project, "SPEC-003");
    assert_eq!(without_tasks["historias"], json!([]));
    assert_eq!(without_tasks["tarefas"], json!([]));
    let from_archive = export(&project, "SPEC-004");
    assert_eq!(from_archive["titulo"], "Arquivada");
    assert_eq!(from_archive["descricao"], "Quatro.");
    assert_eq!(
        from_archive["tarefas"],
        json!([plain_task("TASK-01", "Só", "pending")])
    );
}

#[test]
fn ct10_quick_task_open_and_archived() {
    let project = quick_project("in_progress");
    let expected = json!({
        "formato": 1, "tipo": "avulsa", "id": "QT-001", "titulo": "Avulsa", "descricao": "",
        "estado": "in_progress", "historia": null, "onda": null, "depende_de": [],
        "entrega": null, "subtarefas": [],
    });
    assert_eq!(export(&project, "QT-001"), expected);

    let archived = project.root().join(ARCHIVE).join("QT-001/tasks");
    std::fs::create_dir_all(&archived).unwrap();
    let active = project.root().join(TASKS).join("QT-001");
    std::fs::rename(active, archived.join("QT-001")).unwrap();
    assert_eq!(export(&project, "QT-001"), expected);
}

#[test]
fn ct11_unreadable_state_prints_no_json() {
    let project = Project::new();
    with_stories(&project);
    let path = project.root().join(FIRST_TASK).join("estado.yml");
    let state = std::fs::read_to_string(&path).unwrap();
    let broken = state.replace("status: done", "status: feito");
    assert_ne!(broken, state);
    std::fs::write(&path, &broken).unwrap();
    let line = broken
        .lines()
        .position(|line| line.trim() == "- id: SUB-01")
        .unwrap()
        + 1;
    let error = refused(&project, "SPEC-001");
    assert_has(&error, &format!("TASK-01/estado.yml: linha {line}:"));
}

#[test]
fn rf08_bad_or_unknown_id_is_refused() {
    let project = Project::new();
    let invalid = "ID inválido: 'XPTO'; use PRJ-NNN, SPEC-NNN ou QT-NNN";
    assert_has(&refused(&project, "XPTO"), invalid);
    assert_has(
        &refused(&project, "SPEC-999"),
        "spec SPEC-999 não encontrada",
    );
    assert_has(&refused(&project, "QT-999"), "tarefa QT-999 não encontrada");
    exits(&project, &["export"], 2);
}

#[test]
fn rf08_large_export_stays_whole_json() {
    let project = Project::new();
    let objective = "detalhe ".repeat(6000).trim_end().to_string();
    write_spec(&project, "SPEC-001", "Grande", &objective);
    assert!(objective.len() > 40_000);
    assert_eq!(export(&project, "SPEC-001")["descricao"], objective);
}
