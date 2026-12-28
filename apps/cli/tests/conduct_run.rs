//! `vostok conduct run`: portões mecânicos, paradas, escopo, registro e saída (SPEC-112, TASK-02).

mod aval;
mod common;
mod quick_fixture;

use std::fs;

use aval::{conduct, conduct_grant, snapshot};
use common::advancing::{add_ready, ok, project_for, task_dir, Links, Scene, BASE, TESTS_PROOF};
use common::closing;
use common::detail_fixture::{set_config, set_status, task_file, write_file};
use common::Project;
use serde_json::Value;

const SOURCE: &str = "aval da SPEC-001; vostok conduct run";
const ALL_CHECKS: &str = "C1,C2,C3,C4,C5,C6";
const AUTONOMY: &str = "vostok/config/autonomy.yml";
const LOOPS_TITLE: &str = "## Voltas detectadas";
const SPACE_TITLE: &str = "## Espaço de build";
const SPARSE_BYTES: u64 = 3 * 1024 * 1024 * 1024;

fn on_wave(wave: u32) -> Links<'static> {
    Links {
        wave: Some(wave),
        depends_on: &[],
        closes_after: &[],
    }
}

fn with_command(command: &str) -> Scene<'_> {
    Scene { command, ..BASE }
}

#[track_caller]
fn run_exits(project: &Project, args: &[&str], expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &[&["run"], args].concat());
    assert_eq!(code, expected, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

fn status(project: &Project, id: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    let line = state.lines().find_map(|line| line.strip_prefix("status: "));
    line.unwrap_or_default().to_string()
}

fn decisions(project: &Project, id: &str) -> Vec<String> {
    let path = project.harness().join(format!("work/decisoes/{id}.md"));
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| #"))
        .map(str::to_string)
        .collect()
}

#[track_caller]
fn assert_line(stdout: &str, expected: &str) {
    let found = stdout.lines().any(|line| line == expected);
    assert!(found, "falta a linha {expected:?} em:\n{stdout}");
}

/// Texto da linha que começa por `prefix` (`Parar: ` ou `Próximo: `).
#[track_caller]
fn field<'a>(stdout: &'a str, prefix: &str) -> &'a str {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("sem {prefix:?} em:\n{stdout}"))
}

#[track_caller]
fn assert_field(stdout: &str, prefix: &str, expected: &str) {
    let text = field(stdout, prefix);
    assert!(text.contains(expected), "falta {expected:?} em {text:?}");
}

fn edit(project: &Project, relative: &str, from: &str, to: &str) {
    let text = fs::read_to_string(project.root().join(relative)).unwrap();
    assert!(text.contains(from), "sem {from:?} em {relative}");
    write_file(project, relative, &text.replacen(from, to, 1));
}

fn grant_spec(project: &Project) {
    conduct_grant(project, "SPEC-001", "implemented");
}

/// Tarefa detalhada, com a impressão registrada e à espera da aprovação.
fn add_pending(project: &Project, id: &str) {
    write_file(project, "valor.txt", "a\n");
    closing::add(project, id, closing::PASSING);
    record_manual(project, id);
}

fn record_manual(project: &Project, id: &str) {
    ok(
        project,
        &["task", "adjust", "record-manual", "SPEC-001", id],
    );
}

fn two_pending() -> Project {
    let project = project_for("[]");
    add_pending(&project, "TASK-01");
    add_pending(&project, "TASK-02");
    project
}

/// TASK-01 da onda 1 a finalizar, com o comando dado na Verificação.
fn one_ready(command: &str) -> Project {
    let project = project_for("[]");
    add_ready(&project, "TASK-01", &on_wave(1), &with_command(command));
    project
}

#[test]
fn ct01_approves_the_wave_and_stops_at_execution() {
    let project = two_pending();
    grant_spec(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 3);
    assert_line(&stdout, "Aprovadas: TASK-01, TASK-02 (SPEC-001)");
    assert_line(&stdout, "Próximo: execute-task SPEC-001 onda 1");
    for id in ["TASK-01", "TASK-02"] {
        assert_eq!(status(&project, id), "approved");
    }
    let rows = decisions(&project, "SPEC-001");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let expected =
        format!("| approve-task | Aprovação: TASK-01, TASK-02 | {ALL_CHECKS} | {SOURCE} |");
    assert!(rows[0].ends_with(&expected), "{rows:?}");

    let again = run_exits(&project, &["SPEC-001"], 3);
    assert!(!again.contains("Aprovadas:"), "{again}");
    assert_eq!(decisions(&project, "SPEC-001"), rows);
}

#[test]
fn ct03_task_aval_finishes_only_its_task() {
    let project = one_ready(BASE.command);
    add_ready(&project, "TASK-02", &on_wave(1), &BASE);
    aval::git_init(&project);
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    let stdout = run_exits(&project, &["SPEC-001/TASK-01"], 0);
    assert_line(&stdout, "Concluídas: TASK-01 (SPEC-001)");
    assert_eq!(status(&project, "TASK-01"), "done");
    assert_eq!(status(&project, "TASK-02"), "executed");
    let rows = decisions(&project, "SPEC-001");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].contains("| finish-task | TASK-01: Finalização: TASK-01 |"),
        "{rows:?}"
    );
}

#[test]
fn ct03_quick_aval_finishes_the_quick_task() {
    let project = quick_fixture::quick_project("in_progress");
    ok(&project, &["task", "baseline", "QT-001"]);
    quick_fixture::set_status(&project, "executed");
    aval::git_init(&project);
    conduct_grant(&project, "QT-001", "done");
    let stdout = run_exits(&project, &["QT-001"], 0);
    assert_line(&stdout, "Concluídas: QT-001");
    quick_fixture::assert_line(&quick_fixture::state(&project), "status: done");
    let rows = decisions(&project, "QT-001");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("Finalização: QT-001"), "{rows:?}");
}

#[test]
fn ct03_project_aval_follows_only_the_open_child() {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    aval::clear_project(&project);
    conduct_grant(&project, "PRJ-001", "implemented");
    let child = "vostok/work/specs/refined/SPEC-001-filha-1.md";
    edit(
        &project,
        child,
        "\nstatus: refined\n",
        "\nstatus: planned\n",
    );
    add_pending(&project, "TASK-01");
    let other = project
        .harness()
        .join("work/specs/refined/SPEC-002-filha-2.md");
    let before = fs::read_to_string(&other).unwrap();
    let stdout = run_exits(&project, &["PRJ-001"], 3);
    assert_line(&stdout, "Aprovadas: TASK-01 (SPEC-001)");
    assert_line(&stdout, "Próximo: execute-task SPEC-001 onda 1");
    let rows = decisions(&project, "SPEC-001");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].ends_with("| aval do PRJ-001; vostok conduct run |"),
        "{rows:?}"
    );
    assert_eq!(fs::read_to_string(&other).unwrap(), before);
    assert_eq!(decisions(&project, "SPEC-002"), Vec::<String>::new());
}

#[test]
fn ct04_review_stops_then_the_wave_finishes() {
    let project = project_for("[automática]");
    let proofs = Scene {
        proofs: &[TESTS_PROOF, "EV-01"],
        ..BASE
    };
    add_ready(&project, "TASK-01", &on_wave(1), &proofs);
    grant_spec(&project);
    for _ in 0..2 {
        let stdout = run_exits(&project, &["SPEC-001"], 4);
        assert_field(&stdout, "Parar: ", "TASK-01");
        assert_field(&stdout, "Parar: ", "EV-01");
        assert_ne!(status(&project, "TASK-01"), "done");
    }
    let mut command = project.vostok();
    let shown = command.args(["task", "reviews", "SPEC-001", "TASK-01"]);
    let version = aval::version_of(&aval::stdout_of(shown));
    let version = version.split(' ').next().unwrap_or_default();
    let review = [
        "task",
        "evidence",
        "SPEC-001",
        "TASK-01",
        "--reviewed",
        "EV-01",
        "--version",
        version,
    ];
    ok(&project, &review);
    let stdout = run_exits(&project, &["SPEC-001"], 0);
    assert_line(&stdout, "Concluídas: TASK-01 (SPEC-001, onda 1)");
    assert_eq!(status(&project, "TASK-01"), "done");
    assert_eq!(decisions(&project, "SPEC-001").len(), 1);
}

/// Onda 1 a finalizar com o freio perto e o espaço de build acima do limite; a onda 2 a executar.
fn noisy_project() -> Project {
    let project = one_ready(BASE.command);
    add_ready(&project, "TASK-02", &on_wave(2), &BASE);
    set_status(&project, "TASK-02", "approved");
    let config = "vostok/config/tasks.yml";
    edit(&project, config, "\n  limit_gb: 20\n", "\n  limit_gb: 0\n");
    write_file(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    fs::create_dir_all(project.root().join("app/target")).unwrap();
    let sparse = fs::File::create(project.root().join("app/target/x")).unwrap();
    sparse.set_len(SPARSE_BYTES).unwrap();
    grant_spec(&project);
    for _ in 0..2 {
        assert_eq!(conduct(&project, &["next", "SPEC-001"]).0, 0);
    }
    project
}

#[test]
fn ct09_blocks_appear_in_text_and_json() {
    let stdout = run_exits(&noisy_project(), &["SPEC-001"], 3);
    for title in [LOOPS_TITLE, SPACE_TITLE] {
        assert_eq!(stdout.matches(title).count(), 1, "{title}\n{stdout}");
    }

    let stdout = run_exits(&noisy_project(), &["SPEC-001", "--json"], 3);
    let value: Value = serde_json::from_str(&stdout).unwrap();
    let notices = value["avisos"].as_array().unwrap();
    assert_eq!(notices.len(), 2, "{stdout}");
    for title in [LOOPS_TITLE, SPACE_TITLE] {
        let starting = notices
            .iter()
            .filter(|notice| notice.as_str().unwrap().starts_with(title));
        assert_eq!(starting.count(), 1, "{title}\n{stdout}");
    }
    assert_eq!(value["codigo"], 3);
    assert_eq!(value["proximo"], "execute-task SPEC-001 onda 2");
    assert_eq!(value["tarefas"][0]["id"], "TASK-01");
    assert_eq!(value["passos"][0]["portao"], "finish-task");
    assert_eq!(value["passos"][0]["alvo"], "SPEC-001 onda 1");
    assert_eq!(value["passos"][0]["resultado"], "TASK-01");
}

#[test]
fn ct13_cb01_without_an_active_aval_nothing_runs() {
    let project = two_pending();
    let before = snapshot(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 1);
    assert_field(&stdout, "Parar: ", "SPEC-001 não está sob o aval");
    assert_eq!(snapshot(&project), before);

    grant_spec(&project);
    let revoke = ["revoke", "SPEC-001", "--motivo", "pare"];
    assert_eq!(conduct(&project, &revoke).0, 0);
    let before = snapshot(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 1);
    assert_field(&stdout, "Parar: ", "o aval de SPEC-001 foi revogado");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cb03_long_timeout_approves_nothing() {
    let project = two_pending();
    let verification = format!("{}/verificacao.md", task_dir("TASK-01"));
    let evidence = "- `saida.txt` (automática): `cat valor.txt`\n";
    let limited = format!("{evidence}  - Tempo-limite: 900\n");
    edit(&project, &verification, evidence, &limited);
    record_manual(&project, "TASK-01");
    grant_spec(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 4);
    let exception = "TASK-01: saida.txt com tempo-limite de 900 s (padrão 120 s)";
    assert_field(&stdout, "Parar: ", exception);
    for id in ["TASK-01", "TASK-02"] {
        assert_eq!(status(&project, id), "pending");
    }
    assert_eq!(decisions(&project, "SPEC-001"), Vec::<String>::new());
}

#[test]
fn cb04_active_brake_stops_for_the_user() {
    let project = one_ready(BASE.command);
    grant_spec(&project);
    for _ in 0..6 {
        assert_eq!(conduct(&project, &["next", "SPEC-001"]).0, 0);
    }
    let stdout = run_exits(&project, &["SPEC-001"], 4);
    assert_field(&stdout, "Parar: ", "freio de emergência");
    assert_line(&stdout, "Próximo: parar-e-perguntar SPEC-001");
    assert_line(&stdout, LOOPS_TITLE);
    assert_eq!(status(&project, "TASK-01"), "executed");
    assert_eq!(decisions(&project, "SPEC-001"), Vec::<String>::new());
}

#[test]
fn cb05_running_task_points_to_wave_close() {
    for with_finishing in [false, true] {
        let project = one_ready(BASE.command);
        set_status(&project, "TASK-01", "in_progress");
        if with_finishing {
            add_ready(&project, "TASK-02", &on_wave(1), &BASE);
        }
        grant_spec(&project);
        let stdout = run_exits(&project, &["SPEC-001"], 3);
        assert_field(&stdout, "Próximo: ", "vostok task wave close SPEC-001 1");
        assert_eq!(status(&project, "TASK-01"), "in_progress");
        if with_finishing {
            assert_eq!(status(&project, "TASK-02"), "executed");
        }
        assert_eq!(decisions(&project, "SPEC-001"), Vec::<String>::new());
    }
}

#[test]
fn rf09_decision_is_written_before_the_step() {
    let project = one_ready("cp vostok/work/decisoes/SPEC-001.md visto.md; echo passou");
    grant_spec(&project);
    run_exits(&project, &["SPEC-001"], 0);
    let seen = fs::read_to_string(project.root().join("visto.md")).unwrap();
    assert!(
        seen.contains("| finish-task | Finalização da onda 1: TASK-01 |"),
        "{seen}"
    );
}

#[test]
fn rf09_unknown_check_refuses_the_gate() {
    let project = two_pending();
    let anchor = "\n# Quem confere as evidências";
    let extra = format!("  C7: \"Outra.\"\n{anchor}");
    edit(&project, AUTONOMY, anchor, &extra);
    grant_spec(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 4);
    assert_field(&stdout, "Parar: ", "C7");
    for id in ["TASK-01", "TASK-02"] {
        assert_eq!(status(&project, id), "pending");
    }
    assert_eq!(decisions(&project, "SPEC-001"), Vec::<String>::new());
}

#[test]
fn rf03_missing_delivery_text_stops_for_the_agent() {
    let project = one_ready(BASE.command);
    let state = format!("{}/estado.yml", task_dir("TASK-01"));
    let text = task_file(&project, "TASK-01", "estado.yml");
    write_file(&project, &state, &format!("{text}flow: 2\n"));
    grant_spec(&project);
    let stdout = run_exits(&project, &["SPEC-001"], 3);
    assert_field(&stdout, "Parar: ", "entrega.md");
    let describe = "vostok task describe SPEC-001 TASK-01";
    assert_field(&stdout, "Próximo: ", describe);
    assert_field(
        &stdout,
        "Próximo: ",
        "; depois, vostok conduct run SPEC-001",
    );
    let notice = "Revisão do código da TASK-01 não rodou";
    assert!(stdout.contains(notice), "{stdout}");
    assert_ne!(status(&project, "TASK-01"), "done");
}
