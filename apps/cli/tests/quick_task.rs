//! Tarefa avulsa `QT-NNN`: o ID único nos comandos de tarefa e a avulsa fora das specs
//! (SPEC-108, TASK-01).

mod aval;
mod common;

use common::advancing::{criteria, ok, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::{set_config, write_file};
use common::Project;

const QUICK_DIR: &str = "vostok/work/tasks/QT-001";
const COMMIT_NEXT: &str =
    "Próximo: vostok task commit propose QT-001 para commitar a tarefa avulsa";
const METRICS: &str = "spec: <ID>\ntask: TASK-01\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\ncalls: 3\nturns: 1\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\nequivalent: 1000\nactive_seconds: 60\nwaits: 0\nwait_seconds: 0\nmax_context: 0\ntruncated_outputs: 0\n";

fn write_quick(project: &Project, id: &str, status: &str, checks: String) {
    let state = format!("id: {id}\nkind: quick\ntitle: \"Avulsa\"\nstatus: {status}\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n");
    let parts = [
        ("estado.yml", state),
        (
            "execucao.md",
            "### Mudar\n\n- `a.txt` (alterar): muda.\n".to_string(),
        ),
        ("verificacao.md", checks),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ];
    for (name, text) in parts {
        write_file(project, &format!("vostok/work/tasks/{id}/{name}"), &text);
    }
}

fn quick_project(status: &str) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    write_file(&project, "a.txt", "um\n");
    write_quick(&project, "QT-001", status, verification(PASSING, ""));
    project
}

fn state_of(project: &Project, id: &str) -> String {
    let path = project
        .harness()
        .join("work/tasks")
        .join(id)
        .join("estado.yml");
    std::fs::read_to_string(path).unwrap()
}

fn state(project: &Project) -> String {
    state_of(project, "QT-001")
}

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run_vostok(project: &Project, args: &[&str]) -> (i32, String, String) {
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

fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{text}"
    );
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

fn refused(project: &Project, args: &[&str], line: &str) {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 1, "{args:?}\n{stdout}\n{stderr}");
    assert_line(&stderr, line);
}

fn approve_by_hand(project: &Project) {
    ok(project, &["task", "adjust", "record-manual", "QT-001"]);
    let text = state(project);
    let hash = text
        .lines()
        .find_map(|line| line.strip_prefix("content_hash:"))
        .expect("content_hash no estado")
        .trim()
        .to_string();
    let approved = text.replace("status: pending", "status: approved");
    let separator = if approved.ends_with('\n') { "" } else { "\n" };
    write_file(
        project,
        &format!("{QUICK_DIR}/estado.yml"),
        &format!("{approved}{separator}approved_hash: {hash}\n"),
    );
}

fn start_by_hand(project: &Project) {
    approve_by_hand(project);
    passes(project, &["task", "start", "QT-001"]);
    write_file(project, "a.txt", "dois\n");
}

fn run_checks(project: &Project) {
    let tests = passes(project, &["task", "tests", "QT-001"]);
    assert_has(&tests, "Testes de QT-001 passaram.");
    let regression = passes(project, &["task", "regression", "QT-001"]);
    assert_has(
        &regression,
        "Sem regressão em QT-001: 1 comando(s) iguais ao baseline.",
    );
    let evidence = passes(project, &["task", "evidence", "QT-001"]);
    assert_has(&evidence, "1 item(ns). Resultado: passed.");
}

#[test]
fn single_id_loads_the_quick_task() {
    let project = quick_project("pending");
    let single = passes(&project, &["task", "load", "QT-001"]);
    assert_line(&single, "- `a.txt` (alterar): muda.");
    let pair = passes(&project, &["task", "load", "QT-001", "QT-001"]);
    assert_eq!(single, pair);
}

#[test]
fn single_id_collects_the_baseline() {
    let project = quick_project("in_progress");
    let stdout = passes(&project, &["task", "baseline", "QT-001"]);
    assert!(
        stdout
            .lines()
            .any(|line| line.starts_with("Baseline de QT-001 coletado em")),
        "{stdout}"
    );
    assert!(project
        .harness()
        .join("work/tasks/QT-001/evidencias/baseline")
        .is_dir());
}

#[test]
fn single_id_starts_and_checks_the_quick_task() {
    let project = quick_project("pending");
    start_by_hand(&project);
    assert_line(&state(&project), "status: in_progress");
    let stdout = passes(&project, &["task", "check", "QT-001"]);
    assert_has(&stdout, "Verificação de QT-001 passou");
}

#[test]
fn single_id_runs_tests_regression_and_evidence() {
    let project = quick_project("pending");
    start_by_hand(&project);
    run_checks(&project);
    let state = state(&project);
    for line in [
        "tests_result: passed",
        "regression_result: passed",
        "evidence_result: passed",
    ] {
        assert_line(&state, line);
    }
}

#[test]
fn single_id_finishes_without_spec_lines() {
    let project = quick_project("pending");
    start_by_hand(&project);
    run_checks(&project);
    passes(&project, &["task", "mark-criteria", "QT-001", "1"]);
    for name in ["executivo.md", "tecnico.md"] {
        write_file(
            &project,
            &format!("{QUICK_DIR}/{name}"),
            "Texto da conclusão.\n",
        );
    }
    let stdout = passes(&project, &["task", "finish", "QT-001"]);
    assert_line(&stdout, "Tarefa QT-001 concluída: status 'done'.");
    assert_line(&stdout, COMMIT_NEXT);
    for text in [
        "vostok task status",
        "Todas as tarefas de",
        "ainda não concluídas",
    ] {
        assert_lacks(&stdout, text);
    }
    assert_line(&state(&project), "status: done");
}

#[test]
fn single_id_advances_to_done() {
    let project = quick_project("in_progress");
    passes(&project, &["task", "baseline", "QT-001"]);
    let executed = state(&project).replace("status: in_progress", "status: executed");
    write_file(&project, &format!("{QUICK_DIR}/estado.yml"), &executed);
    let stdout = passes(&project, &["task", "advance", "QT-001"]);
    assert!(
        !stdout.lines().any(|line| line.starts_with("Parar:")),
        "{stdout}"
    );
    assert_line(&stdout, COMMIT_NEXT);
    assert_line(&state(&project), "status: done");
}

#[test]
fn single_id_prints_the_brief_with_the_quick_folder() {
    let project = quick_project("pending");
    start_by_hand(&project);
    let stdout = passes(&project, &["task", "brief", "QT-001"]);
    assert_has(&stdout, "Grave em `vostok/work/tasks/QT-001/frases.json` ");
    assert_has(
        &stdout,
        "Verifique com `vostok task check QT-001` até passar.",
    );
    assert_lacks(&stdout, "QT-001/QT-001");
    assert_lacks(&stdout, "QT-001 QT-001");
}

#[test]
fn single_id_changes_the_title() {
    let project = quick_project("pending");
    ok(&project, &["task", "adjust", "record-manual", "QT-001"]);
    passes(
        &project,
        &["task", "set", "QT-001", "--titulo", "Outro título"],
    );
    assert_line(&state(&project), "title: \"Outro título\"");
}

#[test]
fn single_id_rehearses_the_quick_task() {
    let project = quick_project("pending");
    let stdout = passes(&project, &["task", "rehearse", "QT-001"]);
    assert_has(&stdout, "| QT-001 | Verificação testes.txt |");
    assert!(project.harness().join("work/tasks/QT-001/ensaio").is_dir());
}

#[test]
fn single_id_lists_the_reviews() {
    let project = quick_project("pending");
    start_by_hand(&project);
    let stdout = passes(&project, &["task", "reviews", "QT-001"]);
    assert_line(&stdout, "### Conferências da QT-001");
    assert_has(&stdout, "| QT-001 | in_progress |");
}

#[test]
fn single_id_carries_the_accepted_review_to_another_quick_task() {
    let project = quick_project("in_progress");
    set_config(&project, "evidence_review_kinds", "[automática]");
    for id in ["QT-001", "QT-002"] {
        write_quick(&project, id, "in_progress", verification(PASSING, "ok"));
        passes(&project, &["task", "baseline", id]);
    }
    for step in ["tests", "regression", "evidence"] {
        passes(&project, &["task", step, "QT-001"]);
    }
    passes(
        &project,
        &[
            "task",
            "evidence",
            "QT-001",
            "--reviewed",
            "EV-01",
            "--reviewed",
            "EV-02",
        ],
    );
    passes(&project, &["task", "tests", "QT-002"]);
    passes(&project, &["task", "regression", "QT-002"]);
    let stdout = passes(&project, &["task", "evidence", "QT-002"]);
    assert_has(
        &stdout,
        "Conferências mantidas (hash igual): EV-01 saida.txt",
    );
    assert_line(&state_of(&project, "QT-002"), "evidence_result: passed");
}

#[test]
fn mixed_pair_is_refused() {
    let project = quick_project("pending");
    let with_task = "Erro: a tarefa avulsa QT-001 recebe só o ID dela, sem TASK-01";
    refused(&project, &["task", "load", "QT-001", "TASK-01"], with_task);
    refused(
        &project,
        &["task", "reviews", "QT-001", "TASK-01"],
        with_task,
    );
    refused(
        &project,
        &["task", "load", "SPEC-001", "QT-001"],
        "Erro: a tarefa avulsa QT-001 recebe só o ID dela, sem SPEC-001",
    );
}

#[test]
fn spec_commands_refuse_the_quick_id() {
    let project = quick_project("pending");
    let line = "Erro: QT-001 é uma tarefa avulsa, não uma spec; use: vostok task load QT-001";
    for args in [
        vec!["spec", "show", "QT-001"],
        vec!["spec", "validate", "QT-001"],
        vec!["spec", "approve", "validate", "QT-001"],
    ] {
        refused(&project, &args, line);
    }
}

fn write_metrics(project: &Project, id: &str) {
    write_file(
        project,
        &format!("vostok/work/metrics/{id}/TASK-01.yml"),
        &METRICS.replace("<ID>", id),
    );
}

#[test]
fn quick_folder_is_not_a_spec() {
    let project = quick_project("in_progress");
    aval::write_spec(&project, "SPEC-001", "planned");
    write_metrics(&project, "SPEC-001");
    write_metrics(&project, "QT-001");
    let (code, _, stderr) = run_vostok(&project, &["task", "status", "QT-001"]);
    assert_eq!(code, 1, "{stderr}");
    assert_has(&stderr, "ID de spec inválido: 'QT-001'");
    let list = passes(&project, &["spec", "list"]);
    assert_line(&list, "| SPEC-001 | X | planned | refined/SPEC-001-x.md |");
    assert_lacks(&list, "QT-001");
    let (code, stdout, stderr) = run_vostok(&project, &["metrics", "report"]);
    assert_eq!(code, 0, "{stderr}");
    assert_line(&stdout, "SPEC-001 · fonte transcript");
    assert_lacks(&stdout, "QT-001");
    assert_lacks(&stderr, "QT-001");
}

#[test]
fn conduct_propose_ignores_the_quick_folder() {
    let project = quick_project("in_progress");
    aval::write_spec(&project, "SPEC-001", "planned");
    aval::write_task(&project, "SPEC-001", "TASK-01", "in_progress", true);
    refused(
        &project,
        &["task", "start"],
        "Erro: Uso: vostok task start|baseline <SPEC_ID> <TASK_ID>",
    );
    let stdout = passes(&project, &["conduct", "propose"]);
    assert_line(
        &stdout,
        "1. tarefa SPEC-001/TASK-01 (in_progress) até done (sugerida)",
    );
    assert_lacks(&stdout, "QT-001");
}
