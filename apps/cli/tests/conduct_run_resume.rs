//! `vostok conduct run`: aval perdido no meio, portão repetido, retomada e trava (SPEC-112, TASK-02).

mod aval;
mod common;

use std::fs::{self, File};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

use aval::{conduct, conduct_grant, snapshot};
use common::advancing::{add_ready, project_for, Links, Scene, BASE, FAILING};
use common::detail_fixture::{set_status, task_file, write_file};
use common::Project;
use serde_json::Value;

const FINISHED: &str = "Concluídas: TASK-01 (SPEC-001, onda 1)";
const BUSY: &str = "outro vostok conduct run está em andamento neste projeto";

#[cfg(unix)]
const POLL: Duration = Duration::from_millis(20);
#[cfg(unix)]
const DEADLINE: Duration = Duration::from_secs(30);
#[cfg(unix)]
const SLOW: &str = "touch iniciado; for i in $(seq 600); do [ -f liberar ] && break; sleep 0.05; done; echo passou";

fn on_wave(wave: u32) -> Links<'static> {
    Links {
        wave: Some(wave),
        depends_on: &[],
        closes_after: &[],
    }
}

#[track_caller]
fn run_exits(project: &Project, extra: &[&str], expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &[&["run", "SPEC-001"], extra].concat());
    assert_eq!(code, expected, "{stdout}\n{stderr}");
    stdout
}

fn status(project: &Project, id: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    let line = state.lines().find_map(|line| line.strip_prefix("status: "));
    line.unwrap_or_default().to_string()
}

fn decision_count(project: &Project) -> usize {
    let path = project.harness().join("work/decisoes/SPEC-001.md");
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("| finish-task |"))
        .count()
}

#[track_caller]
fn assert_line(stdout: &str, expected: &str) {
    let found = stdout.lines().any(|line| line == expected);
    assert!(found, "falta a linha {expected:?} em:\n{stdout}");
}

fn stop_reason(stdout: &str) -> &str {
    let line = stdout.lines().find_map(|line| line.strip_prefix("Parar: "));
    line.unwrap_or_default()
}

fn grant_spec(project: &Project) {
    conduct_grant(project, "SPEC-001", "implemented");
}

fn ready_with(command: &str) -> Project {
    let project = project_for("[]");
    let scene = Scene { command, ..BASE };
    add_ready(&project, "TASK-01", &on_wave(1), &scene);
    project
}

/// Duas ondas a finalizar; a Verificação da primeira muda o aval.
fn two_waves(command: &str) -> Project {
    let project = ready_with(command);
    add_ready(&project, "TASK-02", &on_wave(2), &BASE);
    project
}

#[track_caller]
fn stops_before_the_second_wave(project: &Project, reason: &str) {
    let stdout = run_exits(project, &[], 4);
    assert_line(&stdout, FINISHED);
    let found = stop_reason(&stdout);
    assert!(found.contains(reason), "falta {reason:?} em {found:?}");
    assert_eq!(status(project, "TASK-01"), "done");
    assert_eq!(status(project, "TASK-02"), "executed");
    assert_eq!(decision_count(project), 1);
}

#[test]
fn cb02_revoked_in_the_middle_stops_before_the_next_gate() {
    let exe = env!("CARGO_BIN_EXE_vostok");
    let command = format!("\"{exe}\" conduct revoke SPEC-001 --motivo pare; echo passou");
    let project = two_waves(&command);
    grant_spec(&project);
    stops_before_the_second_wave(&project, "o aval de SPEC-001 foi revogado");
}

#[test]
fn cb02_changed_rule_stops_before_the_next_gate() {
    let project = two_waves("sed -i.bak 's/^max_decisions: 0/max_decisions: 9/' vostok/config/autonomy.yml; echo passou");
    grant_spec(&project);
    stops_before_the_second_wave(&project, "a regra de confiança mudou");
}

#[test]
fn cb02_decision_limit_stops_before_the_next_gate() {
    let project = two_waves(BASE.command);
    let config = project.harness().join("config/autonomy.yml");
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.contains("\nmax_decisions: 0\n"), "{text}");
    let limited = text.replace("\nmax_decisions: 0\n", "\nmax_decisions: 1\n");
    fs::write(&config, limited).unwrap();
    grant_spec(&project);
    stops_before_the_second_wave(&project, "limite de decisões");
}

#[test]
fn rf12_repeated_gate_stops_the_loop() {
    let project = ready_with(BASE.command);
    set_status(&project, "TASK-01", "approved");
    let links = Links {
        depends_on: &["TASK-01"],
        ..on_wave(1)
    };
    add_ready(&project, "TASK-02", &links, &BASE);
    grant_spec(&project);
    let stdout = run_exits(&project, &[], 3);
    assert_line(
        &stdout,
        "Parar: o portão se repetiu sem mudança de estado: a TASK-02 foi executada",
    );
    assert_line(&stdout, "Próximo: finish-task SPEC-001 TASK-02");
    assert!(!stdout.contains("Concluídas:"), "{stdout}");
    assert_eq!(decision_count(&project), 1);
}

#[test]
fn rf13_retry_after_failed_tests_keeps_one_decision() {
    let project = ready_with(FAILING);
    grant_spec(&project);
    let stdout = run_exits(&project, &[], 3);
    assert!(!stdout.contains("Concluídas:"), "{stdout}");
    assert_eq!(decision_count(&project), 1);
    write_file(&project, "a.txt", "dois\n");
    let stdout = run_exits(&project, &[], 0);
    assert_line(&stdout, FINISHED);
    assert_eq!(decision_count(&project), 1);
}

fn lock_path(project: &Project) -> PathBuf {
    project.harness().join(".state/autonomy/conduct-run.lock")
}

#[cfg(unix)]
#[track_caller]
fn wait_until(what: &str, ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < DEADLINE, "prazo esgotado: {what}");
        std::thread::sleep(POLL);
    }
}

/// O teto de saída roda o comando num processo filho: só o grupo inteiro pega os dois.
#[cfg(unix)]
fn kill_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let status = Command::new("kill")
        .args(["-9", "--", &group])
        .status()
        .unwrap();
    assert!(status.success(), "kill {group}");
    child.wait().unwrap();
}

#[cfg(unix)]
#[test]
fn ct12_cb09_killed_run_is_resumed() {
    let project = ready_with(SLOW);
    grant_spec(&project);
    let mut child = Command::new(env!("CARGO_BIN_EXE_vostok"))
        .args(["conduct", "run", "SPEC-001"])
        .current_dir(project.root())
        .env("PWD", project.root())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let started = project.root().join("iniciado");
    wait_until("o começo dos testes", || started.is_file());
    kill_group(&mut child);
    write_file(&project, "liberar", "");
    let lock = lock_path(&project);
    wait_until("a trava livre", || {
        File::open(&lock).is_ok_and(|file| file.try_lock().is_ok())
    });
    assert!(lock.is_file());
    assert_ne!(status(&project, "TASK-01"), "done");
    let stdout = run_exits(&project, &[], 0);
    assert_line(&stdout, FINISHED);
    assert_eq!(status(&project, "TASK-01"), "done");
    assert_eq!(decision_count(&project), 1);
}

#[test]
fn ct12_rf14_second_run_is_refused() {
    let project = ready_with(BASE.command);
    grant_spec(&project);
    let path = lock_path(&project);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let held = File::create(&path).unwrap();
    held.try_lock().unwrap();
    let before = snapshot(&project);
    let stdout = run_exits(&project, &[], 1);
    assert_eq!(stop_reason(&stdout), BUSY);
    let stdout = run_exits(&project, &["--json"], 1);
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["codigo"], 1);
    assert_eq!(value["parar"], BUSY);
    assert_eq!(snapshot(&project), before);
    drop(held);
    let stdout = run_exits(&project, &[], 0);
    assert_line(&stdout, FINISHED);
}
