//! `vostok conduct run`: onde a chamada para e quem age depois (SPEC-112, TASK-02).

mod aval;
mod common;

use std::fs;

use aval::{conduct, conduct_grant, snapshot};
use common::advancing::{add_ready, ok, project_for, task_dir, Links, Scene, BASE, TESTS_PROOF};
use common::closing;
use common::detail_fixture::{run, set_config, set_status, task_file, write_file};
use common::Project;

const AGAIN: &str = "; depois, vostok conduct run SPEC-001";
const PENDING_PRINT: &str = "TASK-01: evidências: EV-01";
const DELIVERY: &str = "## O que foi executado\n\nMudou o arquivo.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nA saída mostra ok.\n";

/// Só tem a evidência da Verificação, que ninguém precisa conferir.
const NO_REVIEW: Scene = Scene { echo: "", ..BASE };

fn on_wave(wave: u32) -> Links<'static> {
    Links {
        wave: Some(wave),
        depends_on: &[],
        closes_after: &[],
    }
}

#[track_caller]
fn run_exits(project: &Project, id: &str, expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &["run", id]);
    assert_eq!(code, expected, "{id}\n{stdout}\n{stderr}");
    stdout
}

fn status(project: &Project, id: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    let line = state.lines().find_map(|line| line.strip_prefix("status: "));
    line.unwrap_or_default().to_string()
}

fn decision_count(project: &Project, spec: &str) -> usize {
    let path = project.harness().join(format!("work/decisoes/{spec}.md"));
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("vostok conduct run |"))
        .count()
}

/// Confere que a linha `prefix` contém cada texto.
#[track_caller]
fn assert_field(stdout: &str, prefix: &str, expected: &[&str]) {
    let line = stdout.lines().find_map(|line| line.strip_prefix(prefix));
    let line = line.unwrap_or_else(|| panic!("sem {prefix:?} em:\n{stdout}"));
    for text in expected {
        assert!(line.contains(text), "falta {text:?} em {line:?}");
    }
}

fn grant_spec(project: &Project) {
    conduct_grant(project, "SPEC-001", "implemented");
}

fn limit_to_one(project: &Project) {
    let config = "vostok/config/autonomy.yml";
    let text = fs::read_to_string(project.root().join(config)).unwrap();
    assert!(text.contains("\nmax_decisions: 0\n"), "{text}");
    let limited = text.replace("\nmax_decisions: 0\n", "\nmax_decisions: 1\n");
    write_file(project, config, &limited);
}

fn one_ready(kinds: &str, scene: &Scene) -> Project {
    let project = project_for(kinds);
    add_ready(&project, "TASK-01", &on_wave(1), scene);
    project
}

/// Passa a tarefa ao fluxo novo, com o texto de entrega escrito.
fn make_lean(project: &Project, id: &str) {
    let state = task_file(project, id, "estado.yml");
    let dir = task_dir(id);
    write_file(
        project,
        &format!("{dir}/estado.yml"),
        &format!("{state}flow: 2\n"),
    );
    write_file(project, &format!("{dir}/entrega.md"), DELIVERY);
}

/// Onda 1 com a TASK-01 à espera do usuário e a TASK-02 a finalizar; a TASK-03 fica na onda 2.
fn mixed_wave() -> Project {
    let print = Scene {
        proofs: &[TESTS_PROOF, "EV-01"],
        ..BASE
    };
    let project = one_ready("[automática]", &print);
    // O avanço gera as evidências e para na conferência delas.
    run(&project, &["task", "advance", "SPEC-001", "TASK-01"]);
    set_status(&project, "TASK-01", "awaiting_review");
    add_ready(&project, "TASK-02", &on_wave(1), &NO_REVIEW);
    add_ready(&project, "TASK-03", &on_wave(2), &NO_REVIEW);
    for id in ["TASK-01", "TASK-02", "TASK-03"] {
        make_lean(&project, id);
    }
    project
}

#[test]
fn ct04_free_work_goes_on_before_the_review() {
    let project = mixed_wave();
    set_status(&project, "TASK-03", "approved");
    grant_spec(&project);
    let stdout = run_exits(&project, "SPEC-001", 3);
    assert!(stdout.contains("Concluídas: TASK-02 (SPEC-001, onda 1)"));
    assert_field(&stdout, "Parar: ", &[PENDING_PRINT]);
    assert_field(&stdout, "Próximo: ", &["execute-task SPEC-001 onda 2"]);
    assert_eq!(status(&project, "TASK-01"), "awaiting_review");
    assert_eq!(decision_count(&project, "SPEC-001"), 1);
}

#[test]
fn ct04_review_is_asked_after_the_last_mechanical_gate() {
    let project = mixed_wave();
    grant_spec(&project);
    let stdout = run_exits(&project, "SPEC-001", 4);
    for line in [
        "Concluídas: TASK-02 (SPEC-001, onda 1)",
        "Concluídas: TASK-03 (SPEC-001, onda 2)",
    ] {
        assert!(stdout.contains(line), "falta {line:?} em:\n{stdout}");
    }
    assert_field(&stdout, "Parar: ", &[PENDING_PRINT]);
    assert_field(&stdout, "Próximo: ", &["--reviewed <EV-NN>", AGAIN]);
    assert_eq!(decision_count(&project, "SPEC-001"), 2);
}

/// A TASK-02 só fecha com a TASK-01, então o portão dela volta igual.
#[test]
fn ct04_same_gate_after_a_review_stop_is_for_the_user() {
    let project = mixed_wave();
    let state = task_file(&project, "TASK-02", "estado.yml");
    let state = state.replace("depends_on: []", "depends_on: [TASK-01]");
    let path = format!("{}/estado.yml", task_dir("TASK-02"));
    write_file(&project, &path, &state);
    grant_spec(&project);
    let stdout = run_exits(&project, "SPEC-001", 4);
    assert_field(&stdout, "Parar: ", &[PENDING_PRINT]);
    assert!(!stdout.contains("se repetiu"), "{stdout}");
    assert_eq!(status(&project, "TASK-02"), "executed");
}

/// `PRJ-001` sob o aval, com a SPEC-001 planejada; `add` cria a TASK-01 dela.
fn project_aval(add: impl Fn(&Project)) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[]");
    aval::clear_project(&project);
    limit_to_one(&project);
    conduct_grant(&project, "PRJ-001", "implemented");
    let child = "vostok/work/specs/refined/SPEC-001-filha-1.md";
    let text = fs::read_to_string(project.root().join(child)).unwrap();
    let planned = text.replace("\nstatus: refined\n", "\nstatus: planned\n");
    write_file(&project, child, &planned);
    add(&project);
    project
}

#[test]
fn cb02_lost_child_aval_asks_for_the_child() {
    let project = project_aval(|project| {
        write_file(project, "valor.txt", "a\n");
        closing::add(project, "TASK-01", closing::PASSING);
        let record = ["task", "adjust", "record-manual", "SPEC-001", "TASK-01"];
        ok(project, &record);
    });
    let stdout = run_exits(&project, "PRJ-001", 4);
    assert!(stdout.contains("Aprovadas: TASK-01 (SPEC-001)"), "{stdout}");
    let next = [
        "vostok conduct propose SPEC-001)",
        "; depois, vostok conduct run PRJ-001",
    ];
    assert_field(&stdout, "Parar: ", &["limite de decisões"]);
    assert_field(&stdout, "Próximo: ", &next);
    assert_eq!(status(&project, "TASK-01"), "approved");
    assert_eq!(decision_count(&project, "SPEC-001"), 1);
}

#[test]
fn rf13_run_after_the_recorded_end_is_still_reached() {
    let project = one_ready("[]", &BASE);
    grant_spec(&project);
    run_exits(&project, "SPEC-001", 0);
    let before = snapshot(&project);
    let stdout = run_exits(&project, "SPEC-001", 0);
    assert!(!stdout.contains("Concluídas:"), "{stdout}");
    assert_field(&stdout, "Próximo: ", &["vostok commit check"]);
    assert_eq!(status(&project, "TASK-01"), "done");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cb02_limit_reached_before_the_first_gate_is_for_the_user() {
    let project = one_ready("[]", &BASE);
    add_ready(&project, "TASK-02", &on_wave(2), &BASE);
    limit_to_one(&project);
    grant_spec(&project);
    run_exits(&project, "SPEC-001", 4);
    let before = snapshot(&project);
    let stdout = run_exits(&project, "SPEC-001", 4);
    assert!(!stdout.contains("Concluídas:"), "{stdout}");
    assert_field(&stdout, "Parar: ", &["limite de decisões"]);
    assert_field(
        &stdout,
        "Próximo: ",
        &["vostok conduct propose SPEC-001)", AGAIN],
    );
    assert_eq!(status(&project, "TASK-02"), "executed");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cb01_aval_ended_off_the_destination_before_the_first_gate_fails() {
    let project = one_ready("[]", &BASE);
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    set_status(&project, "TASK-01", "cancelled");
    let stdout = run_exits(&project, "SPEC-001/TASK-01", 1);
    assert_field(&stdout, "Parar: ", &["a TASK-01 foi cancelada"]);
    let next = ["vostok conduct propose SPEC-001/TASK-01)"];
    assert_field(&stdout, "Próximo: ", &next);
    assert_eq!(status(&project, "TASK-01"), "cancelled");
    assert_eq!(decision_count(&project, "SPEC-001"), 0);
}

/// A Verificação tira o projeto de `clear`, o que termina o aval dele.
#[test]
fn cb02_aval_ended_off_the_destination_after_a_gate_is_for_the_user() {
    let leave = "sed -i.bak 's/^status: clear/status: approved/' vostok/work/projects/PRJ-001/estado.yml; echo passou";
    let scene = Scene {
        command: leave,
        ..BASE
    };
    let project = project_aval(|project| {
        add_ready(project, "TASK-01", &on_wave(1), &scene);
        add_ready(project, "TASK-02", &on_wave(2), &BASE);
    });
    let stdout = run_exits(&project, "PRJ-001", 4);
    assert!(stdout.contains("Concluídas: TASK-01 (SPEC-001, onda 1)"));
    assert_field(&stdout, "Parar: ", &["o projeto saiu de clear"]);
    let next = [
        "vostok conduct propose PRJ-001)",
        "; depois, vostok conduct run PRJ-001",
    ];
    assert_field(&stdout, "Próximo: ", &next);
    assert_eq!(status(&project, "TASK-02"), "executed");
    assert_eq!(decision_count(&project, "SPEC-001"), 1);
}

#[test]
fn rf02_refused_validation_approves_nothing() {
    let project = project_for("[]");
    write_file(&project, "valor.txt", "a\n");
    closing::add(&project, "TASK-01", closing::PASSING);
    grant_spec(&project);
    let stdout = run_exits(&project, "SPEC-001", 3);
    assert_field(&stdout, "Parar: ", &["não podem ser aprovadas"]);
    let next = ["adjust-task SPEC-001 TASK-01", AGAIN];
    assert_field(&stdout, "Próximo: ", &next);
    assert_eq!(status(&project, "TASK-01"), "pending");
    assert_eq!(decision_count(&project, "SPEC-001"), 0);
}

#[test]
fn rf05_queued_and_blocked_tasks_say_who_acts() {
    for (state, code, next) in [
        ("queued", 3, "vostok task begin SPEC-001 TASK-01"),
        ("blocked", 4, "vostok task resume SPEC-001 TASK-01"),
    ] {
        let project = one_ready("[]", &BASE);
        set_status(&project, "TASK-01", state);
        grant_spec(&project);
        let stdout = run_exits(&project, "SPEC-001", code);
        assert_field(&stdout, "Parar: ", &["TASK-01"]);
        assert_field(&stdout, "Próximo: ", &[next, AGAIN]);
        assert_eq!(status(&project, "TASK-01"), state);
        assert_eq!(decision_count(&project, "SPEC-001"), 0);
    }
}

#[test]
fn rf05_rejected_evidence_goes_back_to_the_agent() {
    let project = one_ready("[automática]", &BASE);
    run(&project, &["task", "advance", "SPEC-001", "TASK-01"]);
    let mut reject = vec!["task", "evidence", "SPEC-001", "TASK-01"];
    reject.extend(["--rejected", "EV-01", "--motivo", "saída errada"]);
    ok(&project, &reject);
    grant_spec(&project);
    let stdout = run_exits(&project, "SPEC-001", 3);
    assert_field(&stdout, "Parar: ", &["evidência recusada pelo usuário"]);
    let next = ["vostok task wave advance SPEC-001 1", AGAIN];
    assert_field(&stdout, "Próximo: ", &next);
    assert_eq!(status(&project, "TASK-01"), "in_progress");
    assert_eq!(decision_count(&project, "SPEC-001"), 0);
}
