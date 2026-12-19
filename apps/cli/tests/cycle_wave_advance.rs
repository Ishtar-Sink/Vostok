//! `vostok task wave advance`: as tarefas prontas da onda num só pedido (SPEC-111, TASK-07).

mod aval;
mod common;

use aval::{conduct_grant, snapshot};
use common::advancing::{
    add_ready, project_for, task_dir, Links, Scene, BASE, FAILING, TESTS_PROOF,
};
use common::detail_fixture::{set_status, task_file, write_file};
use common::Project;
use serde_json::Value;

const TESTS_REASON: &str = "testes: a tentativa 1 de 2 falhou; saída em validation/tests.out";
const EV_REASON: &str = "evidências: EV-01 a conferir pelo usuário";
const EV_NEXT: &str = "mostrar EV-01 ao usuário e, com a resposta dele, rodar vostok task evidence SPEC-001 TASK-01 --reviewed <EV-NN> ou --rejected <EV-NN> --motivo \"<palavras do usuário>\"; depois, vostok task advance SPEC-001 TASK-01";
const DOC_REASON: &str = "documentos: o documento executivo.md de TASK-02 ainda está no template; escreva-o a partir de vostok task describe";
const COMMIT_NEXT: &str = "Próximo: vostok task commit propose SPEC-001 --onda 1";
const AGENT_NEXT: &str = "Próximo: vostok task describe SPEC-001 TASK-02; depois, vostok task advance SPEC-001 TASK-02; depois, vostok task wave advance SPEC-001 1";

fn wave<'a>(depends_on: &'a [&'a str], closes_after: &'a [&'a str]) -> Links<'a> {
    Links {
        wave: Some(1),
        depends_on,
        closes_after,
    }
}

fn wave_advance(project: &Project, extra: &[&str]) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(["task", "wave", "advance", "SPEC-001", "1"])
        .args(extra)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn status(project: &Project, id: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    state
        .lines()
        .find_map(|line| line.strip_prefix("status: "))
        .unwrap_or_default()
        .to_string()
}

fn row<'a>(stdout: &'a str, id: &str) -> &'a str {
    let table = stdout
        .split("### Decisões do usuário")
        .next()
        .unwrap_or_default();
    let prefix = format!("| {id} |");
    let found: Vec<&str> = table
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .collect();
    match found.as_slice() {
        [line] => line,
        _ => panic!("sem uma única linha de {id} na tabela:\n{stdout}"),
    }
}

fn tail(stdout: &str) -> (&str, &str) {
    let lines: Vec<&str> = stdout.lines().collect();
    match lines.as_slice() {
        [.., before, last] => (before, last),
        _ => panic!("saída com menos de duas linhas:\n{stdout}"),
    }
}

fn rows(project: &Project, id: &str, text: &str) -> usize {
    let record = task_file(project, id, "registro.md");
    record.lines().filter(|line| line.contains(text)).count()
}

fn position(stdout: &str, line: &str) -> usize {
    stdout
        .find(line)
        .unwrap_or_else(|| panic!("sem `{line}`:\n{stdout}"))
}

fn evidence_and_document() -> Project {
    let project = project_for("[automática]");
    let proofs = Scene {
        proofs: &[TESTS_PROOF, "EV-01"],
        ..BASE
    };
    add_ready(&project, "TASK-01", &wave(&[], &[]), &proofs);
    add_ready(
        &project,
        "TASK-02",
        &wave(&[], &[]),
        &Scene { echo: "", ..BASE },
    );
    let executive = format!("{}/executivo.md", task_dir("TASK-02"));
    write_file(&project, &executive, concat!("#", "{TASK_EXECUTIVE}\n"));
    project
}

/// TASK-01 fecha depois da TASK-02, e a TASK-03 já está concluída.
fn ordered_by_waits() -> Project {
    let project = project_for("[]");
    add_ready(&project, "TASK-01", &wave(&[], &["TASK-02"]), &BASE);
    add_ready(&project, "TASK-02", &wave(&[], &[]), &BASE);
    add_ready(&project, "TASK-03", &wave(&[], &[]), &BASE);
    set_status(&project, "TASK-03", "done");
    project
}

#[test]
fn wave_advance_finishes_the_independent_task_and_explains_the_others() {
    let project = project_for("[]");
    let failing = Scene {
        command: FAILING,
        ..BASE
    };
    add_ready(&project, "TASK-01", &wave(&[], &[]), &failing);
    add_ready(&project, "TASK-02", &wave(&[], &[]), &BASE);
    add_ready(&project, "TASK-03", &wave(&["TASK-01"], &[]), &BASE);
    let record = task_file(&project, "TASK-03", "registro.md");
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    assert!(
        stdout.contains("### Avanço da onda 1 da SPEC-001"),
        "{stdout}"
    );
    assert!(
        stdout.contains("| Tarefa | Status | Resultado | Motivo |"),
        "{stdout}"
    );
    let first = format!("| TASK-01 | validating | parou | {TESTS_REASON} |");
    let second = "| TASK-02 | done | concluída | - |";
    let third = "| TASK-03 | executed | fora | espera TASK-01 (validating) |";
    assert_eq!(row(&stdout, "TASK-01"), first);
    assert_eq!(row(&stdout, "TASK-02"), second);
    assert_eq!(row(&stdout, "TASK-03"), third);
    assert!(position(&stdout, &first) < position(&stdout, second));
    assert!(position(&stdout, second) < position(&stdout, third));
    assert!(!stdout.contains("### Decisões do usuário"), "{stdout}");
    assert!(!stdout.contains("Testes de TASK-01 falharam"), "{stdout}");
    assert!(
        stdout.contains("Critérios sem marcar de TASK-01:"),
        "{stdout}"
    );
    assert!(
        stdout.contains("- 1: os testes da tarefa ainda não passaram"),
        "{stdout}"
    );
    assert_eq!(
        tail(&stdout),
        (
            "Parar: onda 1: trabalho do agente em TASK-01",
            "Próximo: corrigir o código de \"Mudar\" e rodar de novo vostok task advance SPEC-001 TASK-01; sem mudança no código, os testes não rodam de novo; depois, vostok task wave advance SPEC-001 1"
        )
    );
    assert_eq!(status(&project, "TASK-02"), "done");
    assert_eq!(status(&project, "TASK-03"), "executed");
    assert_eq!(task_file(&project, "TASK-03", "registro.md"), record);
}

#[test]
fn wave_advance_leaves_out_who_closes_after_a_stopped_task() {
    let project = project_for("[]");
    let failing = Scene {
        command: FAILING,
        ..BASE
    };
    add_ready(&project, "TASK-01", &wave(&[], &[]), &failing);
    add_ready(&project, "TASK-02", &wave(&[], &["TASK-01"]), &BASE);
    add_ready(&project, "TASK-03", &wave(&[], &["TASK-02"]), &BASE);
    let files = |project: &Project| -> Vec<String> {
        ["TASK-02", "TASK-03"]
            .iter()
            .flat_map(|id| {
                [
                    task_file(project, id, "estado.yml"),
                    task_file(project, id, "registro.md"),
                ]
            })
            .collect()
    };
    let before = files(&project);
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    assert_eq!(
        row(&stdout, "TASK-02"),
        "| TASK-02 | executed | fora | espera TASK-01 (validating) |"
    );
    assert_eq!(
        row(&stdout, "TASK-03"),
        "| TASK-03 | executed | fora | espera TASK-02 (executed) |"
    );
    assert_eq!(files(&project), before);
}

#[test]
fn wave_advance_orders_by_the_waits_before_the_id() {
    let project = ordered_by_waits();
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let first = "| TASK-02 | done | concluída | - |";
    let second = "| TASK-01 | done | concluída | - |";
    let last = "| TASK-03 | done | fora | concluída |";
    assert_eq!(row(&stdout, "TASK-02"), first);
    assert_eq!(row(&stdout, "TASK-01"), second);
    assert_eq!(row(&stdout, "TASK-03"), last);
    assert!(position(&stdout, first) < position(&stdout, second));
    assert!(position(&stdout, second) < position(&stdout, last));
    assert!(!stdout.contains("Parar:"), "{stdout}");
    assert_eq!(stdout.lines().last(), Some(COMMIT_NEXT), "{stdout}");
}

#[test]
fn wave_advance_stops_for_the_agent_then_for_the_user() {
    let project = evidence_and_document();
    let decision = format!("| TASK-01 | {EV_REASON} | {EV_NEXT} |");
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    let ev_row = format!("| parou | {EV_REASON} |");
    let doc_row = format!("| parou | {DOC_REASON} |");
    assert!(row(&stdout, "TASK-01").ends_with(&ev_row), "{stdout}");
    assert!(row(&stdout, "TASK-02").ends_with(&doc_row), "{stdout}");
    assert!(stdout.contains("### Decisões do usuário"), "{stdout}");
    assert!(
        stdout.contains("| Tarefa | Decisão | Próximo |"),
        "{stdout}"
    );
    assert!(stdout.contains(&decision), "{stdout}");
    let task_02_lines = stdout
        .lines()
        .filter(|line| line.starts_with("| TASK-02 |"))
        .count();
    assert_eq!(task_02_lines, 1, "{stdout}");
    assert!(
        stdout.contains("- 2: EV-01 espera a conferência do usuário"),
        "{stdout}"
    );
    assert_eq!(
        tail(&stdout),
        ("Parar: onda 1: trabalho do agente em TASK-02", AGENT_NEXT)
    );
    let executive = format!("{}/executivo.md", task_dir("TASK-02"));
    write_file(&project, &executive, "Texto executivo.\n");
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 4, "{stdout}\n{stderr}");
    assert_eq!(
        row(&stdout, "TASK-02"),
        "| TASK-02 | done | concluída | - |"
    );
    assert!(stdout.contains(&decision), "{stdout}");
    assert_eq!(
        tail(&stdout),
        (
            "Parar: onda 1: decisão do usuário em TASK-01",
            "Próximo: pedir ao usuário as decisões de TASK-01 (tabela Decisões do usuário); depois, vostok task wave advance SPEC-001 1"
        )
    );
    assert_ne!(status(&project, "TASK-01"), "done");
}

fn json_of(project: &Project) -> (i32, Value) {
    let (code, stdout, stderr) = wave_advance(project, &["--json"]);
    let value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("JSON inválido ({error}):\n{stdout}\n{stderr}"));
    (code, value)
}

#[test]
fn wave_advance_json_has_the_same_data_and_the_exit_code() {
    let (code, value) = json_of(&evidence_and_document());
    assert_eq!(code, 3, "{value}");
    assert_eq!(value["codigo"], 3, "{value}");
    assert_eq!(value["parar"], "onda 1: trabalho do agente em TASK-02");
    let next = AGENT_NEXT.strip_prefix("Próximo: ").unwrap();
    assert_eq!(value["proximo"], next, "{value}");
    assert_eq!(value["onda"], 1, "{value}");
    let tasks = value["tarefas"].as_array().expect("tarefas");
    assert_eq!(tasks.len(), 2, "{value}");
    assert_eq!(tasks[0]["id"], "TASK-01");
    assert_eq!(tasks[0]["resultado"], "parou");
    assert_eq!(tasks[0]["motivo"], EV_REASON);
    assert_eq!(tasks[1]["motivo"], DOC_REASON);
    let decisions = serde_json::json!([
        {"tarefa": "TASK-01", "motivo": EV_REASON, "proximo": EV_NEXT}
    ]);
    assert_eq!(value["decisoes"], decisions, "{value}");
    let criterion = serde_json::json!({
        "tarefa": "TASK-01",
        "numero": 2,
        "ligado": true,
        "motivo": "EV-01 espera a conferência do usuário"
    });
    let criteria = value["criterios"].as_array().expect("criterios");
    assert!(criteria.contains(&criterion), "{value}");
    let (code, value) = json_of(&ordered_by_waits());
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["codigo"], 0, "{value}");
    assert_eq!(value["parar"], Value::Null, "{value}");
    assert_eq!(value["decisoes"], serde_json::json!([]), "{value}");
    let next = COMMIT_NEXT.strip_prefix("Próximo: ").unwrap();
    assert_eq!(value["proximo"], next, "{value}");
}

#[test]
fn wave_advance_refuses_an_unknown_wave_and_changes_nothing() {
    let project = project_for("[]");
    add_ready(&project, "TASK-01", &wave(&[], &[]), &BASE);
    let before = snapshot(&project);
    let output = project
        .vostok()
        .args(["task", "wave", "advance", "SPEC-001", "9"])
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(
        stderr.contains("a onda 9 não existe na SPEC-001; ondas: 1"),
        "{stderr}"
    );
    assert!(stdout.is_empty(), "{stdout}");
    assert!(snapshot(&project) == before, "a pasta mudou");
}

#[test]
fn wave_advance_outside_the_task_aval_needs_pedido() {
    let project = project_for("[]");
    add_ready(&project, "TASK-01", &wave(&[], &[]), &BASE);
    add_ready(&project, "TASK-02", &wave(&[], &[]), &BASE);
    conduct_grant(&project, "SPEC-001/TASK-02", "done");
    let before = snapshot(&project);
    let (code, stdout, stderr) = wave_advance(&project, &[]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(
        stderr.contains("a TASK-01 está fora do aval ativo da TASK-02 (SPEC-001)"),
        "{stderr}"
    );
    assert!(snapshot(&project) == before, "a pasta mudou");
    let (code, stdout, stderr) = wave_advance(&project, &["--pedido", "finalize a onda"]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(status(&project, "TASK-01"), "done");
    assert_eq!(status(&project, "TASK-02"), "done");
    for gate in ["task wave advance", "task finish"] {
        let line = format!("| pedido | liberado | {gate}: finalize a onda |");
        assert_eq!(rows(&project, "TASK-01", &line), 1, "{line}");
    }
    assert_eq!(rows(&project, "TASK-02", "| pedido | liberado |"), 0);
}
