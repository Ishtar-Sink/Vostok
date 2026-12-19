//! `vostok task wave close`: o fechamento da execução da onda (SPEC-111, TASK-06).

mod aval;
mod common;

use aval::{conduct_grant, snapshot, write_spec};
use common::closing::*;
use common::detail_fixture::{run, write_file};
use common::Project;
use serde_json::Value;

const REVIEWERS: &str =
    "diff_reviewers:\n  revisor:\n    quando: [\"*.txt\"]\n    momento: after_check\n";
const GENERATED: &str = "| evidências antecipadas | geradas |";

fn close(project: &Project, args: &[&str]) -> (bool, String, String) {
    let mut full = vec!["task", "wave", "close", SPEC];
    full.extend_from_slice(args);
    run(project, &full)
}

fn code(project: &Project, args: &[&str]) -> i32 {
    let mut full = vec!["task", "wave", "close", SPEC];
    full.extend_from_slice(args);
    project
        .vostok()
        .args(full)
        .output()
        .unwrap()
        .status
        .code()
        .unwrap()
}

fn with_reviewer(project: &Project) {
    write_file(project, "vostok/config/reviews.yml", REVIEWERS);
}

fn running_wave(review_kinds: &str, verify: [&str; 2]) -> Project {
    let project = project(review_kinds);
    for (id, block) in ["TASK-01", "TASK-02"].into_iter().zip(verify) {
        add(&project, id, block);
        start(&project, id);
    }
    project
}

fn with_personas() -> Project {
    let project = running_wave("[]", [PASSING, PASSING]);
    with_reviewer(&project);
    add(&project, "TASK-03", PASSING);
    approve(&project, "TASK-03");
    project
}

fn last_line(stdout: &str) -> &str {
    stdout.trim_end().lines().last().unwrap_or_default()
}

fn files_of(project: &Project) -> Vec<String> {
    ["TASK-01", "TASK-02"]
        .iter()
        .flat_map(|id| [state(project, id), record(project, id)])
        .collect()
}

#[test]
fn wave_close_checks_lists_personas_and_generates_the_evidence() {
    let project = with_personas();
    let (_, stdout, stderr) = close(&project, &["1"]);
    assert_eq!(code(&project, &["1"]), 3, "{stdout}{stderr}");
    for expected in [
        "### Fechamento da onda 1 da SPEC-001",
        "| TASK-01 | executed | parou | personas after_check a disparar: revisor |",
        "| TASK-02 | executed | parou | personas after_check a disparar: revisor |",
        "| TASK-03 | approved | fora | ainda não iniciada |",
        "### Personas after_check a disparar",
        "| TASK-01 | revisor | não |",
        "Parar: onda 1: trabalho do agente em TASK-01, TASK-02",
    ] {
        assert!(stdout.contains(expected), "{expected}\n{stdout}");
    }
    assert!(last_line(&stdout).starts_with("Próximo: disparar as personas after_check da tabela (vostok review brief diff SPEC-001 <TASK> --persona <nome> --rodada 1)"), "{stdout}");
    assert!(record(&project, "TASK-01").contains(GENERATED));
    assert!(record(&project, "TASK-02").contains(GENERATED));
    assert!(!record(&project, "TASK-03").contains("evidências antecipadas"));
    assert!(state(&project, "TASK-03").contains("status: approved"));
}

#[test]
fn wave_close_does_not_generate_the_evidence_of_a_failed_check() {
    let project = running_wave("[]", [FAILING, PASSING]);
    let (_, stdout, stderr) = close(&project, &["1"]);
    assert_eq!(code(&project, &["1"]), 3, "{stdout}{stderr}");
    assert!(stdout.contains("| TASK-01 | in_progress | parou | verificação falhou; ver vostok task check SPEC-001 TASK-01 |"), "{stdout}");
    assert!(
        stdout.contains("| TASK-02 | executed | ok | - |"),
        "{stdout}"
    );
    assert!(!record(&project, "TASK-01").contains("evidências antecipadas"));
    assert!(record(&project, "TASK-02").contains(GENERATED));
    assert_eq!(last_line(&stdout), "Próximo: corrigir o que a verificação de TASK-01 apontou (vostok task check SPEC-001 TASK-01) e rodar de novo vostok task wave close SPEC-001 1");
}

#[test]
fn wave_close_with_a_review_to_confirm_stops_for_the_user() {
    let project = running_wave("[automática]", [PASSING, PASSING]);
    let (_, stdout, stderr) = close(&project, &["1"]);
    assert_eq!(code(&project, &["1"]), 4, "{stdout}{stderr}");
    assert!(
        stdout.contains("| TASK-01 | awaiting_review | parou | evidências a conferir: EV-01 |"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Parar: onda 1: decisão do usuário em TASK-01, TASK-02"),
        "{stdout}"
    );
    assert_eq!(last_line(&stdout), "Próximo: pedir ao usuário a conferência das evidências de TASK-01, TASK-02 (vostok task reviews SPEC-001)");
}

#[test]
fn wave_close_with_everything_ready_ends_with_zero() {
    let project = running_wave("[]", [PASSING, PASSING]);
    let (ok, stdout, stderr) = close(&project, &["1"]);
    assert!(ok, "{stdout}{stderr}");
    assert!(
        stdout.contains("| TASK-01 | executed | ok | - |"),
        "{stdout}"
    );
    assert!(!stdout.contains("Parar:"), "{stdout}");
    assert_eq!(
        last_line(&stdout),
        "Próximo: pedir ao usuário a finalização de TASK-01, TASK-02 (vostok task wave advance SPEC-001 1)"
    );
}

#[test]
fn wave_close_without_a_running_task_stops_for_the_agent() {
    let project = project("[]");
    for id in ["TASK-01", "TASK-02"] {
        add(&project, id, PASSING);
        approve(&project, id);
    }
    let (_, stdout, stderr) = close(&project, &["1"]);
    assert_eq!(code(&project, &["1"]), 3, "{stdout}{stderr}");
    assert!(
        stdout.contains("Parar: nenhuma tarefa da onda 1 está em execução"),
        "{stdout}"
    );
    assert_eq!(
        last_line(&stdout),
        "Próximo: iniciar as tarefas da onda (vostok task wave show SPEC-001 1)"
    );
}

#[test]
fn wave_close_refuses_an_unknown_wave_and_changes_nothing() {
    let project = running_wave("[]", [PASSING, PASSING]);
    let before = files_of(&project);
    let (ok, stdout, stderr) = close(&project, &["9"]);
    assert!(!ok, "{stdout}");
    assert_eq!(code(&project, &["9"]), 1);
    assert!(
        stderr.contains("a onda 9 não existe na SPEC-001; ondas: 1"),
        "{stderr}"
    );
    assert_eq!(stdout, "");
    assert_eq!(files_of(&project), before);
}

#[test]
fn wave_close_json_has_the_same_data_and_the_exit_code() {
    let project = with_personas();
    let (_, stdout, stderr) = close(&project, &["1", "--json"]);
    assert_eq!(code(&project, &["1", "--json"]), 3, "{stdout}{stderr}");
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["codigo"], 3);
    assert_eq!(
        value["parar"],
        "onda 1: trabalho do agente em TASK-01, TASK-02"
    );
    assert_eq!(value["onda"], 1);
    let next = value["proximo"].as_str().unwrap();
    assert!(
        next.starts_with("disparar as personas after_check da tabela"),
        "{next}"
    );
    let tasks = value["tarefas"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert_eq!(
        tasks[0],
        serde_json::json!({"id": "TASK-01", "status": "executed", "resultado": "parou", "motivo": "personas after_check a disparar: revisor"})
    );
    assert_eq!(
        value["personas"],
        serde_json::json!([{"tarefa": "TASK-01", "persona": "revisor", "bloqueia": false}, {"tarefa": "TASK-02", "persona": "revisor", "bloqueia": false}])
    );

    let ready = running_wave("[]", [PASSING, PASSING]);
    let (ok, stdout, stderr) = close(&ready, &["1", "--json"]);
    assert!(ok, "{stdout}{stderr}");
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["codigo"], 0);
    assert_eq!(value["parar"], Value::Null);
    assert_eq!(value["personas"], serde_json::json!([]));
}

#[test]
fn wave_close_outside_the_task_aval_needs_pedido() {
    let project = running_wave("[]", [PASSING, PASSING]);
    write_spec(&project, SPEC, "planned");
    conduct_grant(&project, "SPEC-001/TASK-02", "done");
    let before = (snapshot(&project), files_of(&project));
    let (ok, stdout, stderr) = close(&project, &["1"]);
    assert!(!ok, "{stdout}");
    assert_eq!(code(&project, &["1"]), 1);
    assert!(
        stderr.contains("a TASK-01 está fora do aval ativo da TASK-02 (SPEC-001)"),
        "{stderr}"
    );
    assert_eq!(files_of(&project), before.1);
    let (_, stdout, stderr) = close(&project, &["1", "--pedido", "fechar a onda"]);
    assert!(!stderr.contains("fora do aval ativo"), "{stderr}");
    assert!(
        stdout.contains("### Fechamento da onda 1 da SPEC-001"),
        "{stdout}"
    );
}

#[test]
fn task_help_lists_wave_close() {
    let project = project("[]");
    let (ok, stdout, stderr) = run(&project, &["task", "wave", "--help"]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("close"), "{stdout}");
}
