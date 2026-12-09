//! Testes de unidade do nível tarefa: portões, destinos e paradas (SPEC-103, TASK-02).

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::level::{self, Destinations, Standing, Step};
use super::record::{Record, Target};
use super::rule;
use crate::harness::Harness;

const MAIN: &str = "paths:\n  specs: ./work/specs\n  tasks: ./work/tasks\n  state: ./.state\n  archive: ./work/.archive\n  projects: ./work/projects\n  root: ../\n";
const TO_DETAIL: &str = concat!("#", "{TASK_STEPS}");
const DATE: &str = "2026-12-01T12:00:00Z";

fn harness() -> (TempDir, Harness) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("vostok");
    fs::create_dir_all(root.join("config")).unwrap();
    fs::write(root.join("config/main.yml"), MAIN).unwrap();
    put(
        &root.join("config/tasks.yml"),
        include_str!("../../../../../packages/harness/config/tasks.yml"),
    );
    put(
        &root.join("config/specs.yml"),
        include_str!("../../../../../packages/harness/config/specs.yml"),
    );
    (dir, Harness { root })
}

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
}

fn commit_all(h: &Harness) {
    let dir = h.root.parent().unwrap();
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "t@t"],
        &["config", "user.name", "t"],
        &["config", "commit.gpgsign", "false"],
        &["add", "-A"],
        &["commit", "-qm", "base"],
    ] {
        git(dir, args);
    }
}

fn target() -> Target {
    Target::Task {
        spec: "SPEC-001".into(),
        task: "TASK-01".into(),
    }
}

fn record(h: &Harness, ate: &str) -> Record {
    Record {
        target: target(),
        desde: "pending".into(),
        ate: ate.into(),
        pai: None,
        plano: String::new(),
        regra: rule::hash(h),
        motivo: "pode".into(),
        data: DATE.into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn write_task(h: &Harness, status: &str, block: &[String], detailed: bool, extra: &str) {
    let folder = h.root.join("work/tasks/SPEC-001/TASK-01");
    let head = format!("id: TASK-01\nspec: SPEC-001\nstatus: {status}\n{extra}");
    put(
        &folder.join("estado.yml"),
        &format!("{head}{}\n", block.join("\n")),
    );
    let steps = if detailed { "1. Faça.\n" } else { TO_DETAIL };
    let text = format!("### Mudar\n\n- `src/a.rs` (criar): x\n\n### Passos\n\n{steps}\n");
    put(&folder.join("execucao.md"), &text);
}

fn task(h: &Harness, status: &str, ate: &str, detailed: bool) {
    write_task(h, status, &record(h, ate).block_lines(), detailed, "");
    commit_all(h);
}

fn next(h: &Harness) -> Step {
    level::next(h, &target())
}

fn stop(text: &str) -> Step {
    Step::Stop(text.into())
}

fn gate(next: &str, reason: &str) -> Step {
    Step::Gate {
        next: next.into(),
        reason: reason.into(),
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn task_next_gives_each_gate_in_cycle_order() {
    let (_dir, h) = harness();
    let cases = [
        ("pending", "approve-task"),
        ("approved", "execute-task"),
        ("queued", "execute-task"),
        ("executed", "finish-task"),
        ("validating", "finish-task"),
    ];
    for (status, skill) in cases {
        task(&h, status, "done", true);
        let expected = gate(
            &format!("{skill} SPEC-001 TASK-01"),
            &format!("a TASK-01 está em {status}"),
        );
        assert_eq!(next(&h), expected, "{status}");
    }
}

#[test]
fn task_done_with_uncommitted_change_gives_approve_commit() {
    let (dir, h) = harness();
    task(&h, "done", "done", true);
    put(&dir.path().join("src/a.rs"), "fn a() {}\n");
    let reason = "a TASK-01 terminou com arquivos sem commit: src/a.rs";
    assert_eq!(next(&h), gate("approve-commit SPEC-001 TASK-01", reason));
}

#[test]
fn task_done_after_commit_ends_the_aval() {
    let (dir, h) = harness();
    put(&dir.path().join("src/a.rs"), "fn a() {}\n");
    task(&h, "done", "done", true);
    let ended = Standing::Ended("a TASK-01 chegou a done".into());
    assert_eq!(level::standing(&h, &target()).unwrap(), ended);
    let reason = "o aval de SPEC-001/TASK-01 terminou: a TASK-01 chegou a done";
    assert_eq!(next(&h), stop(reason));
}

#[test]
fn task_aval_until_executed_ends_at_executed() {
    let (_dir, h) = harness();
    task(&h, "executed", "executed", true);
    let ended = Standing::Ended("a TASK-01 chegou a executed".into());
    assert_eq!(level::standing(&h, &target()).unwrap(), ended);
    let reason = "o aval de SPEC-001/TASK-01 terminou: a TASK-01 chegou a executed";
    assert_eq!(next(&h), stop(reason));
}

#[test]
fn task_to_detail_gives_adjust_task() {
    let (_dir, h) = harness();
    task(&h, "pending", "done", false);
    let reason = "a TASK-01 ainda está a detalhar";
    assert_eq!(next(&h), gate("adjust-task SPEC-001 TASK-01", reason));
}

#[test]
fn task_to_detail_with_open_dependency_stops() {
    let (_dir, h) = harness();
    let block = record(&h, "done").block_lines();
    write_task(&h, "pending", &block, false, "depends_on: [TASK-02]\n");
    put(
        &h.root.join("work/tasks/SPEC-001/TASK-02.md"),
        "---\nid: TASK-02\nstatus: pending\n---\n",
    );
    commit_all(&h);
    let reason = "a TASK-01 espera as dependências: TASK-02 (pending)";
    assert_eq!(next(&h), stop(reason));
}

#[test]
fn task_unreadable_aval_stops() {
    let (_dir, h) = harness();
    write_task(
        &h,
        "pending",
        &strings(&["autonomy:", "  desde: pending"]),
        true,
        "",
    );
    match next(&h) {
        Step::Stop(reason) => assert!(
            reason.starts_with("não foi possível ler SPEC-001/TASK-01"),
            "{reason}"
        ),
        other => panic!("esperava Stop: {other:?}"),
    }
}

#[test]
fn task_unknown_status_stops() {
    let (_dir, h) = harness();
    task(&h, "perdido", "done", true);
    assert_eq!(
        next(&h),
        stop("a TASK-01 tem status desconhecido: \"perdido\"")
    );
}

#[test]
fn task_blocked_stops() {
    let (_dir, h) = harness();
    task(&h, "blocked", "done", true);
    assert_eq!(
        next(&h),
        stop("a TASK-01 está bloqueada; a decisão é do usuário")
    );
}

#[test]
fn task_in_progress_stops() {
    let (_dir, h) = harness();
    task(&h, "in_progress", "done", true);
    assert_eq!(
        next(&h),
        stop("a TASK-01 está em in_progress; nada a avançar sozinho")
    );
}

#[test]
fn task_awaiting_review_stops_for_the_user() {
    let (_dir, h) = harness();
    task(&h, "awaiting_review", "done", true);
    assert_eq!(
        next(&h),
        stop("a TASK-01 espera a conferência das evidências pelo usuário")
    );
}

#[test]
fn task_awaiting_review_finishes_for_the_coordinator() {
    let (_dir, h) = harness();
    put(
        &h.root.join("config/autonomy.yml"),
        "evidence_review: coordenador\n",
    );
    task(&h, "awaiting_review", "done", true);
    assert_eq!(
        next(&h),
        gate(
            "finish-task SPEC-001 TASK-01",
            "a TASK-01 está em awaiting_review"
        )
    );
}

#[test]
fn task_without_aval_stops() {
    let (_dir, h) = harness();
    write_task(&h, "pending", &[], true, "");
    assert_eq!(next(&h), stop("SPEC-001/TASK-01 não está sob o aval"));
}

#[test]
fn task_revoked_aval_stops() {
    let (_dir, h) = harness();
    let mut revoked = record(&h, "done");
    revoked.revogado = Some("2026-12-02T00:00:00Z".into());
    write_task(&h, "pending", &revoked.block_lines(), true, "");
    assert_eq!(next(&h), stop("o aval de SPEC-001/TASK-01 foi revogado"));
}

#[test]
fn task_changed_rule_stops() {
    let (_dir, h) = harness();
    let mut changed = record(&h, "done");
    changed.regra = "abc".into();
    write_task(&h, "pending", &changed.block_lines(), true, "");
    assert_eq!(
        level::standing(&h, &target()).unwrap(),
        Standing::RuleChanged
    );
}

#[test]
fn task_decision_limit_stops() {
    let (_dir, h) = harness();
    put(&h.root.join("config/autonomy.yml"), "max_decisions: 1\n");
    put(
        &h.root.join("work/decisoes/SPEC-001.md"),
        "| # | Data | Decisão |\n|---|---|---|\n| 1 | 2026-12-02T00:00:00Z | x |\n",
    );
    task(&h, "pending", "done", true);
    assert_eq!(
        level::standing(&h, &target()).unwrap(),
        Standing::LimitReached
    );
}

#[test]
fn task_destinations_are_approved_executed_and_done() {
    let (_dir, h) = harness();
    task(&h, "pending", "done", true);
    let expected = Destinations {
        accepted: strings(&["approved", "executed", "done"]),
        suggested: "done".into(),
        alternative: Some("executed".into()),
    };
    assert_eq!(level::destinations(&h, &target()).unwrap(), expected);
}

#[test]
fn task_check_ate_refuses_another_destination() {
    let (_dir, h) = harness();
    task(&h, "pending", "done", true);
    let error = level::check_ate(&h, &target(), "implemented").unwrap_err();
    assert_eq!(
        error.to_string(),
        "o --ate implemented não é destino de task SPEC-001/TASK-01; use um de: approved, executed, done"
    );
    level::check_ate(&h, &target(), "done").unwrap();
}

#[test]
fn task_planned_gates_until_done_and_until_executed() {
    let (_dir, h) = harness();
    task(&h, "pending", "done", true);
    let gates = |ate| level::planned_gates(&h, &target(), ate).unwrap();
    let all = [
        "approve-task",
        "execute-task",
        "finish-task",
        "approve-commit",
    ];
    assert_eq!(gates("done"), strings(&all));
    assert_eq!(gates("executed"), strings(&all[..2]));
    task(&h, "pending", "done", false);
    assert_eq!(gates("approved"), strings(&["adjust-task", "approve-task"]));
}
