//! Lista de ideias da spec (`vostok task later`) e freio de tarefas novas do `vostok plan extend`
//! (SPEC-130, TASK-03).

mod common;

use std::fs;

use common::advancing::{
    add_ready, criteria, ok, project_for, scene, state_of, task_dir, verification,
    write_task_folder, Links, ALONE, BASE, PASSING, RECORD, TESTS_PROOF,
};
use common::detail_fixture::{set_config, set_status, spec_with_status, write_file};
use common::Project;

const SPEC_BODY: &str = "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Um. |\n| RF-02 | Dois. |\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n| CT-01 | Caso. | Rodar. | Ok. | RF-01 |\n\n## Critérios de aceite\n\n- [ ] CA-01: Funciona (RF-01).\n";
const LIST: &str = "vostok/work/tasks/SPEC-001/depois.md";
const PLAN: &str = "vostok/work/plans/SPEC-001.md";
const HEADING: &str = "## Para depois";
const ALL_IDS: &str = "RF-01, RF-02, CT-01";
const BRAKE: &str = "A SPEC-001 já tem tarefa iniciada. Se um critério não fecha sem a tarefa nova, explique ao usuário e use --delivery <IDs>. Senão, guarde com: vostok task later add SPEC-001 \"<título>\" --motivo \"<motivo>\"";
const NOTHING_UNCOVERED: &str = "nenhum ID da spec está sem tarefa";

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

#[track_caller]
fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

#[track_caller]
fn refuses(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(project, args);
    assert_ne!(code, 0, "{args:?}\n{stdout}");
    stderr
}

fn read(project: &Project, relative: &str) -> String {
    fs::read_to_string(project.root().join(relative)).unwrap()
}

fn exists(project: &Project, relative: &str) -> bool {
    project.root().join(relative).exists()
}

fn add(project: &Project, owner: &str, title: &str, reason: &str) {
    passes(
        project,
        &["task", "later", "add", owner, title, "--motivo", reason],
    );
}

fn planned(tasks: &[(&str, &str, &str, &str)]) -> Project {
    let project = Project::new();
    spec_with_status(&project, "planned", SPEC_BODY, tasks);
    project
}

fn covered(status: &str) -> Project {
    planned(&[("TASK-01", status, ALL_IDS, "1")])
}

fn finish(project: &Project, task: &str) -> String {
    for step in ["tests", "regression", "evidence"] {
        ok(project, &["task", step, "SPEC-001", task]);
    }
    ok(project, &["task", "mark-criteria", "SPEC-001", task, "1"]);
    passes(project, &["task", "finish", "SPEC-001", task])
}

fn extend(options: &[&str]) -> Vec<String> {
    ["plan", "extend", "SPEC-001"]
        .iter()
        .chain(options)
        .map(|arg| arg.to_string())
        .collect()
}

#[track_caller]
fn extension_passes(project: &Project, options: &[&str]) -> String {
    let args = extend(options);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    passes(project, &args);
    read(project, PLAN)
}

#[track_caller]
fn extension_refused(project: &Project, options: &[&str]) -> String {
    let args = extend(options);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let stderr = refuses(project, &args);
    assert!(!exists(project, PLAN), "{options:?}");
    stderr
}

#[test]
fn task_later_add_and_list_keep_the_two_ideas() {
    let project = covered("done");
    add(&project, "SPEC-001", "Trocar a|b", "não trava a entrega");
    add(&project, "SPEC-001", "Rever nomes", "é só limpeza");
    let file = read(&project, LIST);
    println!("--- depois.md\n{file}");
    assert!(file.contains("| # | Data | Título | Motivo | Mostrada |"));
    let rows: Vec<&str> = file
        .lines()
        .filter(|line| line.starts_with("| 1 |") || line.starts_with("| 2 |"))
        .collect();
    assert_eq!(rows.len(), 2, "{file}");
    assert!(rows[0].ends_with("| Trocar a\\|b | não trava a entrega | - |"));
    assert!(rows[1].ends_with("| Rever nomes | é só limpeza | - |"));
    let listed = passes(&project, &["task", "later", "list", "SPEC-001"]);
    assert!(listed.contains("1. Trocar a|b: não trava a entrega\n"));
    assert!(listed.contains("2. Rever nomes: é só limpeza\n"));
}

#[test]
fn task_later_refuses_invalid_input() {
    let project = covered("done");
    for (owner, title, reason, message) in [
        ("SPEC-999", "Ideia", "motivo", "SPEC-999"),
        ("../x", "Ideia", "motivo", "../x"),
        ("SPEC-001", "  ", "motivo", "título"),
        ("SPEC-001", "Ideia", "um\ndois", "--motivo"),
    ] {
        let stderr = refuses(
            &project,
            &["task", "later", "add", owner, title, "--motivo", reason],
        );
        assert!(stderr.contains(message), "{stderr}");
        assert!(stderr.contains("nada foi gravado"), "{stderr}");
    }
    assert!(!exists(&project, LIST));
    assert!(!exists(&project, "vostok/work/tasks/SPEC-999"));
}

#[test]
fn task_later_list_without_ideas_says_so() {
    let project = covered("done");
    let stdout = passes(&project, &["task", "later", "list", "SPEC-001"]);
    assert_eq!(stdout.trim_end(), "Nenhuma ideia guardada em SPEC-001.");
}

/// TASK-01 sem baseline e com a aprovação gravada à mão: a cena não tem o que o `task approve` confere.
fn approved_project() -> Project {
    let project = project_for("[]");
    let state = format!("{}/estado.yml", task_dir("TASK-01"));
    write_file(&project, "a.txt", "um\n");
    write_task_folder(&project, "TASK-01", &state_of("TASK-01", "pending"), &BASE);
    ok(
        &project,
        &["task", "adjust", "record-manual", "SPEC-001", "TASK-01"],
    );
    let text = read(&project, &state);
    let hash = text
        .lines()
        .find_map(|line| line.strip_prefix("content_hash:"))
        .expect("content_hash no estado")
        .trim();
    write_file(&project, &state, &format!("{text}approved_hash: {hash}\n"));
    set_status(&project, "TASK-01", "approved");
    project
}

#[test]
fn task_later_list_file_is_not_a_task() {
    let project = approved_project();
    add(&project, "SPEC-001", "Ideia", "fica para depois");
    for args in [
        &["task", "status", "SPEC-001"][..],
        &["task", "start", "SPEC-001", "TASK-01"],
    ] {
        let stdout = passes(&project, args);
        assert!(stdout.contains("TASK-01"), "{stdout}");
        assert!(!stdout.contains("depois"), "{stdout}");
    }
}

#[test]
fn task_later_shows_the_list_once_at_the_last_finish() {
    let project = scene(&BASE);
    add(&project, "SPEC-001", "Trocar a|b", "não trava a entrega");
    add(&project, "SPEC-001", "Rever nomes", "é só limpeza");
    let first = finish(&project, "TASK-01");
    assert_eq!(first.matches(HEADING).count(), 1, "{first}");
    assert!(first.contains("1. Trocar a|b: não trava a entrega\n"));
    assert!(first.contains("2. Rever nomes: é só limpeza\n"));
    set_status(&project, "TASK-01", "executed");
    let second = finish(&project, "TASK-01");
    assert!(!second.contains(HEADING), "{second}");
}

#[test]
fn task_later_waits_for_the_last_task() {
    let project = scene(&BASE);
    let links = Links {
        wave: Some(2),
        ..ALONE
    };
    add_ready(&project, "TASK-02", &links, &BASE);
    add(&project, "SPEC-001", "Rever nomes", "é só limpeza");
    let first = finish(&project, "TASK-01");
    assert!(!first.contains(HEADING), "{first}");
    let last = finish(&project, "TASK-02");
    assert!(last.contains("1. Rever nomes: é só limpeza\n"), "{last}");
}

#[test]
fn task_later_empty_list_shows_nothing() {
    let project = scene(&BASE);
    let stdout = finish(&project, "TASK-01");
    assert!(stdout.contains("Tarefa TASK-01 concluída"), "{stdout}");
    assert!(!stdout.contains(HEADING), "{stdout}");
}

fn quick_project() -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    write_file(&project, "a.txt", "um\n");
    let state = "id: QT-001\nkind: quick\ntitle: \"Avulsa\"\nstatus: in_progress\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n";
    let change = "### Mudar\n\n- `a.txt` (alterar): muda.\n";
    let checks = verification(PASSING, "");
    let done = criteria(&[TESTS_PROOF]);
    for (name, text) in [
        ("estado.yml", state),
        ("execucao.md", change),
        ("verificacao.md", &checks),
        ("criterios.md", &done),
        ("executivo.md", "Texto executivo.\n"),
        ("tecnico.md", "Texto técnico.\n"),
        ("registro.md", RECORD),
    ] {
        write_file(&project, &format!("vostok/work/tasks/QT-001/{name}"), text);
    }
    project
}

#[test]
fn task_later_quick_task_shows_its_list() {
    let project = quick_project();
    ok(&project, &["task", "baseline", "QT-001"]);
    add(&project, "QT-001", "Rever nomes", "é só limpeza");
    for step in ["tests", "regression", "evidence"] {
        ok(&project, &["task", step, "QT-001"]);
    }
    ok(&project, &["task", "mark-criteria", "QT-001", "1"]);
    let stdout = passes(&project, &["task", "finish", "QT-001"]);
    assert!(stdout.contains(HEADING), "{stdout}");
    assert!(
        stdout.contains("1. Rever nomes: é só limpeza\n"),
        "{stdout}"
    );
}

#[test]
fn task_later_brake_refuses_without_reason() {
    let stderr = extension_refused(&covered("done"), &[]);
    assert!(stderr.contains(BRAKE), "{stderr}");
}

#[test]
fn task_later_brake_accepts_delivery() {
    for (id, line) in [("RF-01", "cover_ids: [RF-01]"), ("CA-01", "cover_ids: []")] {
        let plan = extension_passes(&covered("done"), &["--delivery", id]);
        assert!(plan.lines().any(|current| current == line), "{plan}");
    }
}

#[test]
fn task_later_brake_refuses_unknown_delivery() {
    for (ids, wrong) in [
        ("RF-99", "RF-99"),
        ("CT-01", "CT-01"),
        ("RF-01,CA-99", "CA-99"),
    ] {
        let stderr = extension_refused(&covered("done"), &["--delivery", ids]);
        assert!(
            stderr.contains(&format!("--delivery: {wrong} ")),
            "{stderr}"
        );
    }
}

#[test]
fn task_later_brake_accepts_the_user_request() {
    let plan = extension_passes(&covered("done"), &["--pedido", "crie a tarefa"]);
    assert!(plan.contains("\nextends: true\n"), "{plan}");
    let stderr = extension_refused(&covered("done"), &["--pedido", "  "]);
    assert!(stderr.contains("--pedido vazio"), "{stderr}");
}

#[test]
fn task_later_brake_skips_uncovered_and_extend_ids() {
    let uncovered = planned(&[("TASK-01", "done", "RF-01, CT-01", "1")]);
    let plan = extension_passes(&uncovered, &[]);
    assert!(plan.contains("\ncover_ids: [RF-02]\n"), "{plan}");

    let changed = covered("done");
    let spec = "vostok/work/specs/refined/SPEC-001-exemplo.md";
    let text = read(&changed, spec).replacen("---\n", "---\nextend_ids: [RF-02]\n", 1);
    write_file(&changed, spec, &text);
    let plan = extension_passes(&changed, &[]);
    assert!(plan.contains("\ncover_ids: [RF-02]\n"), "{plan}");
}

#[test]
fn task_later_brake_waits_for_a_started_task() {
    for status in ["pending", "approved"] {
        let stderr = extension_refused(&covered(status), &[]);
        assert!(stderr.contains(NOTHING_UNCOVERED), "{stderr}");
        assert!(!stderr.contains("já tem tarefa iniciada"), "{stderr}");
    }
}
