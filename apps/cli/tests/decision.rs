//! Testes de integração de `vostok decision log`: o registro das decisões tomadas sob o aval de
//! condução autônoma e as recusas (SPEC-082).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{failure_stderr, vostok_at, Project};

const ALL: &str = "C1,C2,C3,C4,C5,C6";
const HEADER: &str = "| # | Data | Etapa | Decisão | Checagens | Fonte |";

/// Projeto com a SPEC-001 em rascunho, já sob o aval até `approved`.
fn granted() -> Project {
    let project = Project::new();
    spec_and_grant(&project, "Conduzida");
    project
}

fn spec_and_grant(project: &Project, title: &str) {
    project
        .vostok()
        .args(["spec", "new", title])
        .assert()
        .success();
    grant(project, "SPEC-001");
}

fn grant(project: &Project, id: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", "approved", "--motivo", "conduz",
        ])
        .assert()
        .success();
}

/// Troca um texto de `config/autonomy.yml`, sempre antes do `grant` (o aval guarda o hash do arquivo).
fn set_config(project: &Project, from: &str, to: &str) {
    let file = project.harness().join("config/autonomy.yml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{from} não está em autonomy.yml");
    fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn decisions(project: &Project, id: &str) -> PathBuf {
    project
        .harness()
        .join("work/decisoes")
        .join(format!("{id}.md"))
}

fn log(project: &Project, id: &str, text: &str, checks: &str, etapa: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args([
        "decision", "log", id, text, "--checks", checks, "--etapa", etapa, "--fonte", "RF-02",
    ]);
    command
}

#[test]
fn decision_log_with_aval_and_all_checks_appends_a_row() {
    let project = granted();
    let output = log(
        &project,
        "SPEC-001",
        "Seguir o refinamento",
        ALL,
        "refine-spec",
    )
    .assert()
    .success()
    .get_output()
    .stdout
    .clone();
    assert!(String::from_utf8(output)
        .unwrap()
        .contains("Decisão 1 registrada"),);
    let text = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(text.contains(HEADER), "{text}");
    let row = text
        .lines()
        .find(|line| line.starts_with("| 1 |"))
        .unwrap_or_else(|| panic!("sem a linha 1: {text}"));
    assert!(
        row.contains("| refine-spec | Seguir o refinamento | C1,C2,C3,C4,C5,C6 | RF-02 |"),
        "{row}"
    );
}

#[test]
fn decision_log_twice_keeps_the_first_row_and_numbers_the_second() {
    let project = granted();
    log(&project, "SPEC-001", "Primeira", ALL, "refine-spec")
        .assert()
        .success();
    let first = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    log(&project, "SPEC-001", "Segunda", ALL, "refine-spec")
        .assert()
        .success();
    let second = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(second.starts_with(&first), "{second}");
    assert!(second.contains("| 2 |"), "{second}");
}

#[test]
fn decision_log_without_aval_is_refused_and_writes_nothing() {
    let project = Project::new();
    project
        .vostok()
        .args(["spec", "new", "Sem aval"])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("não está sob o aval"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_of_another_spec_cites_the_owner() {
    let project = granted();
    project
        .vostok()
        .args(["spec", "new", "Outra"])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-002", "X", ALL, "refine-spec"));
    assert!(
        stderr.contains("O aval ativo é da SPEC-001 e vale só para ela"),
        "{stderr}"
    );
    assert!(!decisions(&project, "SPEC-002").exists());
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_after_revoke_or_end_is_refused() {
    let project = granted();
    project
        .vostok()
        .args([
            "spec", "autonomy", "revoke", "SPEC-001", "--motivo", "parar",
        ])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("foi revogado"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());

    let ended = granted();
    let file = ended
        .harness()
        .join("work/specs/draft/SPEC-001-conduzida.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen("status: draft", "status: approved", 1)).unwrap();
    let stderr = failure_stderr(&mut log(&ended, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("terminou"), "{stderr}");
    assert!(!decisions(&ended, "SPEC-001").exists());
}

#[test]
fn decision_log_with_a_missing_check_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5",
        "refine-spec",
    ));
    assert!(stderr.contains("faltam as checagens: C6"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_with_an_unknown_check_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5,C6,C9",
        "refine-spec",
    ));
    assert!(stderr.contains("checagem desconhecida: C9"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_follows_the_checks_of_the_config() {
    let project = Project::new();
    set_config(&project, "  C6:", "  C7: \"Outra.\"\n  C6:");
    spec_and_grant(&project, "Conduzida");
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("faltam as checagens: C7"), "{stderr}");
    log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5,C6,C7",
        "refine-spec",
    )
    .assert()
    .success();
}

#[test]
fn decision_log_with_empty_text_or_invalid_etapa_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "  ", ALL, "refine-spec"));
    assert!(
        stderr.contains("a decisão não pode ficar vazia"),
        "{stderr}"
    );
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "Refine Spec"));
    assert!(stderr.contains("etapa inválida"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_escapes_pipes_and_joins_lines() {
    let project = granted();
    project
        .vostok()
        .args([
            "decision",
            "log",
            "SPEC-001",
            "A | B\nC",
            "--checks",
            ALL,
            "--etapa",
            "refine-spec",
            "--fonte",
            "msg | x",
        ])
        .assert()
        .success();
    let text = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(text.contains("| A \\| B C |"), "{text}");
    assert!(text.contains("| msg \\| x |"), "{text}");
}

#[test]
fn decision_log_without_fonte_is_refused() {
    let project = granted();
    let stderr = failure_stderr(project.vostok().args([
        "decision",
        "log",
        "SPEC-001",
        "X",
        "--checks",
        ALL,
        "--etapa",
        "refine-spec",
    ]));
    assert!(stderr.contains("--fonte"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
    let stderr = failure_stderr(project.vostok().args([
        "decision",
        "log",
        "SPEC-001",
        "X",
        "--checks",
        ALL,
        "--etapa",
        "refine-spec",
        "--fonte",
        "  ",
    ]));
    assert!(stderr.contains("a fonte não pode ficar vazia"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_with_an_efeito_checks_external_effects() {
    let project = granted();
    let with_effect = |project: &Project, effect: &str| {
        let mut command = log(project, "SPEC-001", "Publicar", ALL, "refine-spec");
        command.args(["--efeito", effect]);
        command
    };
    let stderr = failure_stderr(&mut with_effect(&project, "push"));
    assert!(
        stderr.contains("o efeito externo push não está autorizado"),
        "{stderr}"
    );
    let stderr = failure_stderr(&mut with_effect(&project, "deploy"));
    assert!(stderr.contains("efeito desconhecido: deploy"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());

    let other = Project::new();
    set_config(&other, "push: false", "push: true");
    spec_and_grant(&other, "Conduzida");
    with_effect(&other, "push").assert().success();
    let text = fs::read_to_string(decisions(&other, "SPEC-001")).unwrap();
    assert!(text.contains("(efeito: push)"), "{text}");
}

#[test]
fn decision_log_checks_the_validation_of_the_etapa() {
    let project = granted();
    for etapa in ["approve-spec", "approve-plan", "approve-task"] {
        let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, etapa));
        assert!(
            stderr.contains(&format!("a validação da etapa {etapa} não passou (C6)")),
            "{stderr}"
        );
        assert!(!decisions(&project, "SPEC-001").exists());
    }
    log(&project, "SPEC-001", "X", ALL, "refine-spec")
        .assert()
        .success();
}

#[test]
fn decision_log_finish_task_checks_the_tasks() {
    let project = granted();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "finish-task"));
    assert!(
        stderr.contains("a validação da etapa finish-task não passou (C6)"),
        "{stderr}"
    );
    let state = project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01/estado.yml");
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "id: TASK-01\nstatus: blocked\n").unwrap();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "finish-task"));
    assert!(stderr.contains("TASK-01 bloqueada"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
    fs::write(
        &state,
        "id: TASK-01\nstatus: validating\ntests_result: passed\nregression_result: passed\nevidence_result: passed\n",
    )
    .unwrap();
    log(&project, "SPEC-001", "X", ALL, "finish-task")
        .assert()
        .success();
}

#[test]
fn decision_log_at_max_decisions_is_refused() {
    let project = Project::new();
    set_config(&project, "max_decisions: 0", "max_decisions: 1");
    spec_and_grant(&project, "Conduzida");
    log(&project, "SPEC-001", "Primeira", ALL, "refine-spec")
        .assert()
        .success();
    let first = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "Segunda",
        ALL,
        "refine-spec",
    ));
    assert!(
        stderr.contains("atingiu o limite de 1 decisões"),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(decisions(&project, "SPEC-001")).unwrap(),
        first
    );
}

#[test]
fn decision_count_appears_in_the_status() {
    let project = granted();
    for text in ["Primeira", "Segunda"] {
        log(&project, "SPEC-001", text, ALL, "refine-spec")
            .assert()
            .success();
    }
    let output = project
        .vostok()
        .args(["spec", "autonomy", "status", "SPEC-001"])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Decisões registradas: 2"), "{text}");
}

#[test]
fn decision_group_is_in_the_help() {
    let project = Project::new();
    let output = vostok_at(project.root()).arg("--help").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("  decision "), "{text}");
}
