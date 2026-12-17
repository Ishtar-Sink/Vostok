//! Saída comum dos comandos de ciclo: `Parar:`, `Próximo:`, códigos de saída e JSON (SPEC-111).

mod common;

use clap::Parser;
use common::detail_fixture::{fill_task, run, two_roots_project};
use common::Project;
use vostok::cli::Cli;
use vostok::commands::cycle::{
    next,
    outcome::{exit_status, Outcome, StopKind, TaskResult},
};

fn parse(args: &str) -> Cli {
    let words = std::iter::once("vostok").chain(args.split(' '));
    Cli::try_parse_from(words).unwrap()
}

fn next_of(args: &str) -> Option<String> {
    next::after(&parse(args).command)
}

fn task_result(stop: Option<StopKind>) -> TaskResult {
    TaskResult {
        id: "TASK-02".into(),
        status: "awaiting_review".into(),
        result: "parou".into(),
        reason: Some("EV-01 a conferir".into()),
        stop,
    }
}

#[test]
fn outcome_without_stop_has_only_next_and_code_zero() {
    let outcome = Outcome::new("vostok task status SPEC-111");
    assert_eq!(outcome.text(), "Próximo: vostok task status SPEC-111\n");
    assert_eq!(outcome.code(), 0);
}

#[test]
fn outcome_with_agent_stop_puts_stop_before_next_with_code_three() {
    let outcome = Outcome::new("vostok task persist SPEC-111 TASK-02")
        .stopped(StopKind::Agent, "falta a persistência");
    assert_eq!(
        outcome.text(),
        "Parar: falta a persistência\nPróximo: vostok task persist SPEC-111 TASK-02\n"
    );
    assert_eq!(outcome.code(), 3);
}

#[test]
fn outcome_with_user_stop_has_code_four() {
    let outcome = Outcome::new("x").stopped(StopKind::User, "y");
    assert_eq!(outcome.code(), 4);
}

#[test]
fn mixed_task_stops_use_three_while_agent_work_remains() {
    let outcome = Outcome::new("x").with_tasks(vec![
        task_result(Some(StopKind::User)),
        task_result(Some(StopKind::Agent)),
    ]);
    assert_eq!(outcome.code(), 3);
}

#[test]
fn only_user_stops_use_four() {
    let users = Outcome::new("x").with_tasks(vec![
        task_result(Some(StopKind::User)),
        task_result(Some(StopKind::User)),
    ]);
    assert_eq!(users.code(), 4);
    let none = Outcome::new("x").with_tasks(vec![task_result(None), task_result(None)]);
    assert_eq!(none.code(), 0);
}

#[test]
fn json_follows_the_contract() {
    let outcome = Outcome::new("vostok task status SPEC-111")
        .stopped(StopKind::User, "EV-01 a conferir")
        .with_tasks(vec![task_result(Some(StopKind::User))]);
    assert_eq!(
        outcome.json(),
        serde_json::json!({
            "parar": "EV-01 a conferir",
            "proximo": "vostok task status SPEC-111",
            "codigo": 4,
            "tarefas": [{
                "id": "TASK-02",
                "status": "awaiting_review",
                "resultado": "parou",
                "motivo": "EV-01 a conferir",
            }],
        })
    );

    let mut silent = task_result(None);
    silent.reason = None;
    let plain = Outcome::new("n").with_tasks(vec![silent]).json();
    assert_eq!(plain["parar"], serde_json::Value::Null);
    assert_eq!(plain["codigo"], 0);
    assert_eq!(plain["tarefas"][0]["motivo"], serde_json::Value::Null);
}

#[test]
fn finish_turns_a_nonzero_code_into_an_exit_error() {
    assert!(Outcome::new("x").finish(false).is_ok());
    let error = Outcome::new("x")
        .stopped(StopKind::User, "y")
        .finish(false)
        .unwrap_err();
    assert_eq!(exit_status(&error), Some(4));
}

#[test]
fn exit_status_ignores_ordinary_errors() {
    assert_eq!(exit_status(&anyhow::anyhow!("falhou")), None);
}

#[test]
fn next_of_each_existing_command_is_exact() {
    let cases = [
        ("task approve approve SPEC-001 TASK-01", "vostok task status SPEC-001 para escolher a onda; depois vostok task start SPEC-001 <TASK> --model <modelo>"),
        ("task start SPEC-001 TASK-01", "executar os passos de vostok task brief SPEC-001 TASK-01 e, ao terminar, vostok task check SPEC-001 TASK-01"),
        ("task check SPEC-001 TASK-01", "vostok task evidence SPEC-001 TASK-01 --antecipada"),
        ("task finish SPEC-001 TASK-01", "vostok task status SPEC-001 para a próxima tarefa da onda"),
        ("task adjust record SPEC-001 TASK-01 resumo", "com a tarefa pending, pedir a aprovação ao usuário (vostok task approve approve SPEC-001 TASK-01); em execução, seguir os passos mudados"),
        ("review record diff SPEC-001 TASK-01 --persona perf --rodada 2", "corrigir os achados bloqueia e rodar vostok review brief diff SPEC-001 TASK-01 --persona perf --rodada 3; sem achado bloqueia, seguir a skill"),
    ];
    for (args, expected) in cases {
        assert_eq!(next_of(args).as_deref(), Some(expected), "{args}");
    }
}

#[test]
fn next_of_start_in_queue_points_to_begin() {
    assert_eq!(
        next_of("task start SPEC-001 TASK-01 --fila").as_deref(),
        Some("aguardar a vez da tarefa e iniciá-la com vostok task begin SPEC-001 TASK-01")
    );
}

#[test]
fn commands_outside_rf_11_have_no_next() {
    for args in [
        "task approve validate SPEC-001",
        "task load SPEC-001 TASK-01",
        "task status SPEC-001",
        "task tests SPEC-001 TASK-01",
        "task begin SPEC-001 TASK-01",
    ] {
        assert_eq!(next_of(args), None, "{args}");
    }
}

#[test]
fn next_needs_the_ids() {
    assert_eq!(next_of("task finish"), None);
    assert_eq!(next_of("task start"), None);
}

#[test]
fn task_help_still_lists_the_existing_commands() {
    let output = Project::new()
        .vostok()
        .args(["task", "--help"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let help = String::from_utf8(output).unwrap();
    for name in ["approve", "start", "check", "finish", "adjust"] {
        assert!(help.contains(name), "sem {name}: {help}");
    }
}

fn append(project: &Project, task: &str, file: &str) {
    let path = project
        .root()
        .join(format!("vostok/work/tasks/SPEC-001/{task}/{file}"));
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("\nMais uma linha.\n");
    std::fs::write(path, text).unwrap();
}

fn output_of(project: &Project, args: &[&str]) -> String {
    let (ok, out, err) = run(project, args);
    assert!(ok, "{args:?}: {out}{err}");
    out
}

fn assert_ends_with_next(out: &str, command: &str, previous_prefix: &str) {
    let args = format!("task {command} SPEC-001 TASK-01");
    let expected = format!("Próximo: {}", next_of(&args).unwrap());
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.last().copied(), Some(expected.as_str()), "{out}");
    let previous = lines[lines.len() - 2];
    assert!(previous.starts_with(previous_prefix), "{command}: {out}");
}

#[test]
fn last_line_of_each_existing_command_is_next() {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    let ids = ["SPEC-001", "TASK-01"];

    let adjusted = output_of(
        &project,
        &[
            "task",
            "adjust",
            "record",
            ids[0],
            ids[1],
            "detalhe inicial",
        ],
    );
    let expected = format!(
        "Próximo: {}",
        next_of("task adjust record SPEC-001 TASK-01 x").unwrap()
    );
    assert_eq!(
        adjusted.lines().last(),
        Some(expected.as_str()),
        "{adjusted}"
    );

    let approved = output_of(&project, &["task", "approve", "approve", ids[0], ids[1]]);
    let expected = format!(
        "Próximo: {}",
        next_of("task approve approve SPEC-001 TASK-01").unwrap()
    );
    assert_eq!(
        approved.lines().last(),
        Some(expected.as_str()),
        "{approved}"
    );

    let started = output_of(
        &project,
        &["task", "start", ids[0], ids[1], "--model", "sonnet"],
    );
    assert_ends_with_next(&started, "start", "Baseline de TASK-01 coletado em");

    let checked = output_of(&project, &["task", "check", ids[0], ids[1]]);
    assert_ends_with_next(&checked, "check", "Verificação de TASK-01 passou");

    for step in ["tests", "regression", "evidence"] {
        output_of(&project, &["task", step, ids[0], ids[1]]);
    }
    output_of(&project, &["task", "mark-criteria", ids[0], ids[1], "1"]);
    append(&project, "TASK-01", "executivo.md");
    append(&project, "TASK-01", "tecnico.md");
    let finished = output_of(&project, &["task", "finish", ids[0], ids[1]]);
    assert_ends_with_next(
        &finished,
        "finish",
        "Tarefas de SPEC-001 ainda não concluídas",
    );
}

#[test]
fn refused_command_prints_no_next_and_exits_one() {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    let output = project
        .vostok()
        .args(["task", "start", "SPEC-001", "TASK-01"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Próximo:"));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("Erro:"));
}

const FINDINGS: &str = "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | `a.txt:2` | Linha nova lenta | Remova a linha |\n";
const DIFF_TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";

fn git(project: &Project, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn put(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn diff_project() -> Project {
    let project = Project::new();
    let spec = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
    put(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        spec,
    );
    put(&project, "a.txt", "um\n");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let head = git(&project, &["rev-parse", "HEAD"]);
    let state = format!("id: TASK-01\nstatus: in_progress\ndepends_on: []\nbaseline_commit: {head}\nbaseline_dirty: []\n");
    put(&project, &format!("{DIFF_TASK}/estado.yml"), &state);
    let change = "### Mudar\n\n- `a.txt` (alterar): muda.\n";
    put(&project, &format!("{DIFF_TASK}/execucao.md"), change);
    let persona = "# Persona: Perf\n\nRevisa desempenho.\n";
    put(&project, "vostok/personas/custom/perf.md", persona);
    project
}

#[test]
fn review_record_ends_with_next() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");
    let output = project
        .vostok()
        .args([
            "review",
            "record",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
        ])
        .write_stdin(FINDINGS)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.last().copied(),
        Some("Próximo: corrigir os achados bloqueia e rodar vostok review brief diff SPEC-001 TASK-01 --persona perf --rodada 2; sem achado bloqueia, seguir a skill"),
        "{out}"
    );
    assert!(
        lines[lines.len() - 2].contains("1 bloqueia, 0 recomenda, 0 observa"),
        "{out}"
    );
}
