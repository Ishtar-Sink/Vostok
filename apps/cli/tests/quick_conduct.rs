//! Condução da tarefa avulsa pelo aval (SPEC-108, TASK-04).

mod aval;
mod common;
mod quick_fixture;

use aval::{conduct_grant, version_of};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{
    approve_by_hand, assert_has, assert_line, exits, finish_quick, quick_project, read_quick, run,
    set_status, state, verify_quick,
};

const PROPOSE: [&str; 3] = ["conduct", "propose", "QT-001"];
const NEXT: [&str; 3] = ["conduct", "next", "QT-001"];
const STATUS: [&str; 3] = ["conduct", "status", "QT-001"];

fn granted() -> Project {
    let project = quick_project("pending");
    conduct_grant(&project, "QT-001", "done");
    project
}

fn next_gate(project: &Project, gate: &str) {
    let (stdout, _) = exits(project, &NEXT, 0);
    assert_has(&stdout, &format!("{gate} QT-001"));
    assert!(!stdout.contains("QT-001 QT-001"), "{stdout}");
}

#[test]
fn conduct_propose_and_grant_write_the_aval_in_the_quick_state() {
    let project = quick_project("pending");
    let (stdout, _) = exits(&project, &PROPOSE, 0);
    for line in [
        "- ID: QT-001",
        "- Desde: pending",
        "- Até: done (alternativa: executed)",
        "- Portões: approve-task, execute-task, finish-task, approve-commit",
        "- Pai: nenhum",
    ] {
        assert_line(&stdout, line);
    }
    let version = version_of(&stdout);
    let grant = [
        "conduct", "grant", "QT-001", "--ate", "done", "--versao", &version, "--motivo", "conduza",
    ];
    let (stdout, _) = exits(&project, &grant, 0);
    assert_line(
        &stdout,
        "Aval gravado: task QT-001 desde pending até done; pai: nenhum. Vale só para QT-001.",
    );
    let state = state(&project);
    assert_line(&state, "autonomy:");
    assert_line(&state, "  id: QT-001");
}

#[test]
fn conduct_next_walks_the_gates_of_the_quick_task() {
    let project = granted();
    next_gate(&project, "approve-task");
    approve_by_hand(&project);
    next_gate(&project, "execute-task");
    let project = granted();
    finish_quick(&project);
    next_gate(&project, "approve-commit");
}

#[test]
fn conduct_status_and_revoke_of_the_quick_task() {
    let project = granted();
    let (stdout, _) = exits(&project, &STATUS, 0);
    assert_has(
        &stdout,
        "Aval ativo: task QT-001 desde pending até done; pai: nenhum",
    );
    let revoke = ["conduct", "revoke", "QT-001", "--motivo", "pare"];
    let (stdout, _) = exits(&project, &revoke, 0);
    assert_line(
        &stdout,
        "Aval de QT-001 revogado; avais filhos revogados: nenhum.",
    );
    let (stdout, stderr) = exits(&project, &STATUS, 1);
    assert_has(
        &format!("{stdout}{stderr}"),
        "o aval de QT-001 foi revogado",
    );
}

#[test]
fn refuses_conduct_on_unknown_or_promoted_quick_task() {
    let project = granted();
    let (_, stderr) = exits(&project, &["conduct", "propose", "QT-009"], 1);
    assert_has(&stderr, "a tarefa avulsa QT-009 não foi encontrada");
    set_status(&project, "promoted");
    let (stdout, _) = exits(&project, &NEXT, 1);
    assert_has(
        &stdout,
        "Parar: o aval de QT-001 terminou: a QT-001 foi promovida",
    );
}

#[test]
fn advance_under_the_aval_finishes_without_pedido() {
    let project = granted();
    verify_quick(&project);
    exits(
        &project,
        &["task", "advance", "QT-001", "--pedido", "pode"],
        0,
    );
    assert_line(&state(&project), "status: done");
    let record = read_quick(&project, "registro.md");
    assert!(!record.contains("| pedido |"), "{record}");
}

fn load_conduct(project: &Project) -> String {
    let load = |part: &str| {
        let args = ["context", "load", "--skill", "conduct", "--parte", part];
        run(project, &args, "")
    };
    let (code, mut text, stderr) = load("1");
    assert_eq!(code, 0, "{stderr}");
    let total: usize = text
        .lines()
        .next()
        .and_then(|line| line.split(" (parte 1 de ").nth(1))
        .and_then(|rest| rest.trim_end_matches(')').parse().ok())
        .unwrap_or(1);
    for part in 2..=total {
        text.push_str(&load(&part.to_string()).1);
    }
    text
}

#[test]
fn context_load_lists_the_quick_aval() {
    let text = load_conduct(&granted());
    assert_has(&text, "- QT-001: nível tarefa, desde pending, até done");
    assert_has(&text, "vostok conduct status QT-001");
    assert_has(&text, "Na tarefa avulsa");
}

fn log_args<'a>(step: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let base = [
        "decision",
        "log",
        "QT-001",
        "seguir",
        "--checks",
        "C1,C2,C3,C4,C5,C6",
        "--fonte",
        "QT-001",
        "--etapa",
        step,
    ];
    [&base[..], extra].concat()
}

#[test]
fn decision_log_and_report_follow_the_quick_aval() {
    let project = quick_project("pending");
    let (_, stderr) = exits(&project, &log_args("execute-task", &[]), 1);
    assert_has(
        &stderr,
        "QT-001 não está sob o aval; a decisão não foi registrada.",
    );
    conduct_grant(&project, "QT-001", "done");
    let (stdout, _) = exits(&project, &log_args("execute-task", &[]), 0);
    assert_line(&stdout, "Decisão 1 registrada em work/decisoes/QT-001.md.");
    let with_item = log_args("execute-task", &["--item", "QT-001"]);
    let (stdout, _) = exits(&project, &with_item, 0);
    assert_line(&stdout, "Decisão 2 registrada em work/decisoes/QT-001.md.");
    set_status(&project, "blocked");
    let (_, stderr) = exits(&project, &log_args("finish-task", &[]), 1);
    assert_has(&stderr, "QT-001 bloqueada");
    let (stdout, _) = exits(&project, &["decision", "report", "QT-001"], 0);
    assert_line(&stdout, "# Relatório da condução: QT-001");
    assert_has(&stdout, "desde pending, até done");
}

#[test]
fn autonomous_review_reads_the_quick_aval() {
    let project = quick_project("in_progress");
    let review = [
        "task",
        "evidence",
        "QT-001",
        "--reviewed",
        "log.txt",
        "--origem",
        "autonoma",
    ];
    let (_, stderr) = exits(&project, &review, 1);
    assert_has(
        &stderr,
        "QT-001 não está sob o aval; a conferência não foi registrada.",
    );
    conduct_grant(&project, "QT-001", "done");
    let (_, stderr) = exits(&project, &review, 1);
    assert_has(
        &stderr,
        "a conferência autônoma exige evidence_review: coordenador",
    );
}

#[test]
fn commit_under_the_aval_keeps_to_change() {
    let project = granted();
    aval::git_init(&project);
    write_file(&project, "b.txt", "novo\n");
    let (code, _, stderr) = run(&project, &["commit", "commit", "b.txt"], "feat: muda\n");
    assert_eq!(code, 1, "{stderr}");
    assert_has(
        &stderr,
        "arquivos fora de \"Mudar\" das tarefas sob aval (QT-001): b.txt; nada foi commitado",
    );
}
