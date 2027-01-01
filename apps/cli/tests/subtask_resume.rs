//! A tarefa espera as subtarefas e retoma de onde parou: trava, ajuste, bloqueio, briefing, avanço e
//! início de sessão (SPEC-116, RF-09 a RF-12, CT-15 a CT-19, CT-29, CB-10 e CB-11).

mod common;
mod quick_fixture;

use common::advancing::{criteria, ok, state_of, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, assert_line, exits, quick_project, write_quick};
use serde_json::Value;
use vostok::commands::subtask::store::{self, Status};

const TASKS_DIR: &str = "vostok/work/tasks/SPEC-001";
const HEAD: &str = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n";
const DETAIL: &str = "2 de 5 prontas, falta SUB-03 (em execução)";
const GREEN: &str = "vostok task subtask green SPEC-001 TASK-01 --delivery \"<frase>\"";
const SESSION: &str = "- Subtarefas: ";

/// Subtarefa com o ID, a prova e o passo dados.
fn entry(id: usize, title: &str, proof: usize, step: usize) -> String {
    format!("- SUB-{id:02}: {title}\n  - Descrição: Faz.\n  - Teste: `. ./prova.sh {proof}`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: {step}\n")
}

/// `execucao.md` com `steps` passos e a lista dada; sem a subseção quando ela é vazia.
fn execution(steps: usize, list: &[String]) -> String {
    let steps: String = (1..=steps).map(|n| format!("{n}. Passo {n}.\n")).collect();
    let list = match list {
        [] => String::new(),
        list => format!("\n### Subtarefas\n\n{}", list.concat()),
    };
    format!("{HEAD}\n### Passos\n\n{steps}{list}")
}

fn entries(count: usize) -> Vec<String> {
    (1..=count)
        .map(|n| entry(n, &format!("Parte {n}"), n, n))
        .collect()
}

fn write_task(project: &Project, id: &str, text: &str) {
    for (name, text) in [
        ("estado.yml", state_of(id, "in_progress")),
        ("execucao.md", text.to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_file(project, &format!("{TASKS_DIR}/{id}/{name}"), &text);
    }
    ok(project, &["task", "baseline", "SPEC-001", id]);
}

/// TASK-01 em execução, com o baseline coletado e `count` subtarefas, uma por passo.
fn scene(count: usize) -> Project {
    let project = Project::new();
    write_file(&project, "a.txt", "um\n");
    write_file(&project, "tests/um.rs", "teste um\n");
    let spec = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
    let path = "vostok/work/specs/refined/SPEC-001-exemplo.md";
    write_file(&project, path, spec);
    let text = execution(count.max(1), &entries(count));
    write_task(&project, "TASK-01", &text);
    project
}

/// Grava os estados na ordem da lista.
fn mark(project: &Project, statuses: &[Status]) {
    let folder = project.root().join(TASKS_DIR).join("TASK-01");
    let mut items = store::load(&folder).unwrap();
    for (item, status) in items.iter_mut().zip(statuses) {
        item.record.status = *status;
        item.record.before_exit = Some(101);
    }
    store::save(&folder, &items).unwrap();
}

/// 2 de 5 feitas, com a falha da terceira confirmada.
fn half_done() -> Project {
    let project = scene(5);
    mark(&project, &[Status::Done, Status::Done, Status::Red]);
    project
}

#[track_caller]
fn task(project: &Project, verb: &str, extra: &[&str], code: i32) -> String {
    let mut args = vec!["task"];
    args.extend(verb.split(' '));
    args.extend(["SPEC-001", "TASK-01"]);
    args.extend_from_slice(extra);
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

fn state(project: &Project) -> String {
    let path = project.root().join(TASKS_DIR).join("TASK-01/estado.yml");
    std::fs::read_to_string(path).unwrap()
}

/// `(id, estado)` de cada subtarefa, na ordem do `show`.
#[track_caller]
fn shown(project: &Project) -> Vec<(String, String)> {
    let json: Value = serde_json::from_str(&task(project, "subtask show", &["--json"], 0)).unwrap();
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let items = json["subtarefas"].as_array().unwrap();
    items
        .iter()
        .map(|item| (text(&item["id"]), text(&item["estado"])))
        .collect()
}

#[track_caller]
fn assert_shown(project: &Project, expected: &[(&str, &str)]) {
    let found = shown(project);
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(id, state)| (id.as_str(), state.as_str()))
        .collect();
    assert_eq!(found, expected);
}

/// Muda o roteiro pelo ajuste, como a skill faz.
#[track_caller]
fn adjust(project: &Project, text: &str) {
    write_file(project, &format!("{TASKS_DIR}/TASK-01/execucao.md"), text);
    task(project, "adjust validate", &[], 0);
    task(project, "adjust record", &["muda as subtarefas"], 0);
}

#[test]
fn ct15_open_subtask_stops_the_task() {
    let project = half_done();
    let before = state(&project);
    let refusal =
        format!("a tarefa SPEC-001/TASK-01 tem subtarefa em aberto: {DETAIL}; execute: {GREEN}");
    for (verb, extra) in [
        ("check", &[][..]),
        ("tests", &[]),
        ("evidence", &["--antecipada"]),
    ] {
        assert_has(&task(&project, verb, extra, 1), &refusal);
    }
    let text = task(&project, "finish", &[], 1);
    assert_has(&text, &format!("1. subtarefas: {DETAIL} -> {GREEN}"));
    assert_eq!(state(&project), before);
    let output = format!("{TASKS_DIR}/TASK-01/evidencias/validation/check.out");
    assert!(!project.root().join(output).exists(), "a verificação rodou");
}

#[test]
fn ct15_all_done_releases_the_task() {
    let project = scene(5);
    mark(&project, &[Status::Done; 5]);
    let text = task(&project, "advance", &[], 3);
    assert_has(&text, "Parar: a TASK-01 está in_progress");
    assert!(!text.contains("subtarefas"), "{text}");
    task(&project, "check", &[], 0);
    task(&project, "tests", &[], 0);
    let text = task(&project, "finish", &[], 1);
    assert_has(&text, "1. ");
    assert!(!text.contains("subtarefas"), "{text}");
}

#[test]
fn ct15_quick_task_uses_the_single_id() {
    let project = quick_project("in_progress");
    write_quick(&project, "execucao.md", &execution(2, &entries(2)));
    ok(&project, &["task", "baseline", "QT-001"]);
    let (_, stderr) = exits(&project, &["task", "check", "QT-001"], 1);
    assert_has(&stderr, "a tarefa QT-001 tem subtarefa em aberto: 0 de 2 prontas, falta SUB-01 (em execução); execute: vostok task subtask red QT-001");
}

#[test]
fn ct16_adjust_keeps_the_proved_ones() {
    let project = scene(3);
    mark(&project, &[Status::Done, Status::Done]);
    let list = [
        entry(1, "Parte 1", 9, 1),
        entry(2, "Outro título", 2, 2),
        entry(3, "Parte 3", 3, 3),
        entry(4, "Parte 4", 4, 4),
    ];
    adjust(&project, &execution(4, &list));
    let expected = [
        ("SUB-01", "in_progress"),
        ("SUB-02", "done"),
        ("SUB-03", "pending"),
        ("SUB-04", "pending"),
    ];
    assert_shown(&project, &expected);
}

#[test]
fn cb10_removed_or_moved_subtask_keeps_the_rest() {
    let project = scene(3);
    mark(&project, &[Status::Done, Status::Done]);
    let list = [entry(1, "Parte 3", 3, 1), entry(2, "Parte 2", 2, 2)];
    adjust(&project, &execution(2, &list));
    assert_shown(&project, &[("SUB-01", "in_progress"), ("SUB-02", "done")]);
}

#[test]
fn cb11_subtasks_added_while_running_are_required() {
    let project = scene(0);
    adjust(&project, &execution(2, &entries(2)));
    assert_shown(
        &project,
        &[("SUB-01", "in_progress"), ("SUB-02", "pending")],
    );
    let text = task(&project, "check", &[], 1);
    assert_has(
        &text,
        "0 de 2 prontas, falta SUB-01 (em execução); execute: vostok task subtask red SPEC-001 TASK-01",
    );
}

#[test]
fn ct17_block_and_new_baseline_keep_the_state() {
    let project = scene(2);
    mark(&project, &[Status::Done; 2]);
    let done = [("SUB-01", "done"), ("SUB-02", "done")];
    let path = format!("{TASKS_DIR}/TASK-01/estado.yml");
    let blocked = state(&project).replace("status: in_progress", "status: blocked");
    write_file(&project, &path, &blocked);
    task(&project, "resume", &["seguir assim"], 0);
    assert_shown(&project, &done);
    // A retomada leva a tarefa para a validação; aqui ela volta à execução para refazer o baseline.
    let running = state(&project).replace("status: validating", "status: in_progress");
    write_file(&project, &path, &running);
    let baseline = format!("{TASKS_DIR}/TASK-01/evidencias/baseline");
    std::fs::remove_dir_all(project.root().join(baseline)).unwrap();
    task(&project, "baseline", &[], 0);
    assert_shown(&project, &done);
}

#[test]
fn ct17_rejected_evidence_keeps_the_state() {
    let project = scene(2);
    mark(&project, &[Status::Done; 2]);
    task(&project, "check", &[], 0);
    task(&project, "evidence", &["--antecipada"], 0);
    let refusal = ["--rejected", "testes.txt", "--motivo", "falta o total"];
    task(&project, "evidence", &refusal, 0);
    assert_has(&state(&project), "status: in_progress");
    assert_shown(&project, &[("SUB-01", "done"), ("SUB-02", "done")]);
}

#[test]
fn ct18_brief_and_advance_point_to_the_next() {
    let project = half_done();
    let text = task(&project, "advance", &[], 3);
    let stop = format!("Parar: a TASK-01 está in_progress: subtarefas: {DETAIL}");
    assert_line(&text, &stop);
    assert_line(&text, &format!("Próximo: {GREEN}"));
    let text = task(&project, "brief", &[], 0);
    for line in [
        "# Subtarefas",
        "Prontas: 2 de 5",
        "- SUB-03: Parte 3 (em execução)",
        "### SUB-03: Parte 3",
        &format!("Próximo: escrever o código mínimo e rodar {GREEN}"),
        "Uma por vez, na ordem: escreva o teste, rode o `red`, escreva o código e rode o `green` com --delivery \"<frase>\" dizendo o que a subtarefa entregou. Vale no lugar do item 3 do Roteiro.",
    ] {
        assert_line(&text, line);
    }
}

/// Linhas das subtarefas no início de sessão depois de uma compactação.
#[track_caller]
fn session_lines(project: &Project) -> Vec<String> {
    let input = r#"{"session_id":"s","hook_event_name":"SessionStart","source":"compact"}"#;
    let mut command = project.vostok();
    command.args(["hook", "session-start"]).write_stdin(input);
    let output = command.output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    println!("\n$ vostok hook session-start\n{text}");
    assert_eq!(output.status.code(), Some(0));
    assert_has(&text, "- Tarefas in_progress: TASK-01");
    let lines = text.lines().filter(|line| line.starts_with(SESSION));
    lines.map(str::to_string).collect()
}

#[test]
fn ct19_session_shows_only_the_divided_task() {
    let project = half_done();
    write_task(&project, "TASK-02", &execution(1, &[]));
    let expected = format!("{SESSION}TASK-01 2 de 5, próxima SUB-03 (em execução)");
    assert_eq!(session_lines(&project), [expected]);
    let whole = state(&project);
    mark(&project, &[Status::Done; 5]);
    let expected = format!("{SESSION}TASK-01 5 de 5 prontas");
    assert_eq!(session_lines(&project), [expected]);
    let broken = whole.replace("    status: red", "    status: ?");
    assert_ne!(broken, whole);
    let path = format!("{TASKS_DIR}/TASK-01/estado.yml");
    write_file(&project, &path, &broken);
    assert_eq!(session_lines(&project), Vec::<String>::new());
}

#[test]
fn ct29_task_without_subtasks_is_unchanged() {
    let project = scene(0);
    let brief = task(&project, "brief", &[], 0);
    assert_line(&brief, "# Tarefa");
    let advance = task(&project, "advance", &[], 3);
    assert_line(
        &advance,
        "Parar: a TASK-01 está in_progress: a execução ainda não terminou",
    );
    assert_line(&advance, "Próximo: executar os passos de vostok task brief SPEC-001 TASK-01 e, ao terminar, vostok task check SPEC-001 TASK-01");
    for text in [brief, advance] {
        assert!(!text.contains("Subtarefas"), "{text}");
    }
    task(&project, "check", &[], 0);
    task(&project, "tests", &[], 0);
}
