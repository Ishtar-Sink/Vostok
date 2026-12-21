//! Testes de integração de vostok project pause e resume (SPEC-127, RF-11 a RF-15).

mod aval;
mod common;

use std::fs;

use aval::{clear_project, conduct, new_project, project_dir, set_project_line, version_of};
use common::Project;

const PAUSE: [&str; 5] = [
    "project",
    "pause",
    "PRJ-001",
    "--motivo",
    "prioridade mudou",
];
const PROJECT_GRANT: [&str; 8] = [
    "project",
    "autonomy",
    "grant",
    "PRJ-001",
    "--ate",
    "implemented",
    "--motivo",
    "conduza",
];

fn vostok(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn estado(project: &Project) -> String {
    fs::read_to_string(project_dir(project, "PRJ-001").join("estado.yml")).unwrap()
}

fn approved_project() -> Project {
    let project = Project::new();
    new_project(&project, "Loja");
    set_project_line(&project, "PRJ-001", "status:", "status: approved");
    project
}

/// Projeto clear com a versão proposta para o aval, ainda sem aval.
fn clear_with_version() -> (Project, String) {
    let project = Project::new();
    clear_project(&project);
    let (_, out, _) = conduct(&project, &["propose", "PRJ-001", "--ate", "implemented"]);
    let version = version_of(&out);
    (project, version)
}

#[test]
fn pause_then_resume_restores_the_state_file() {
    let project = approved_project();
    let before = estado(&project);

    let (code, out, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 0, "{out}{err}");
    let paused = estado(&project);
    assert!(paused.contains("status: approved\n"), "{paused}");
    let lines: Vec<&str> = paused.lines().collect();
    let autonomy = lines.iter().position(|l| *l == "autonomy: null").unwrap();
    let at = lines
        .iter()
        .position(|l| l.starts_with("paused_at: "))
        .unwrap();
    assert!(at > autonomy, "{paused}");
    assert!(lines[at].ends_with('Z'));
    assert_eq!(lines[at].len(), "paused_at: ".len() + 20, "{}", lines[at]);
    assert_eq!(lines[at + 1], "paused_reason: \"prioridade mudou\"");

    let (code, out, err) = vostok(&project, &["project", "resume", "PRJ-001"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(estado(&project), before);
}

#[test]
fn status_and_list_show_the_pause() {
    let project = approved_project();
    let (_, list, _) = vostok(&project, &["project", "list"]);
    assert!(list.contains("| approved |"), "{list}");

    vostok(&project, &PAUSE);
    let (_, status, _) = vostok(&project, &["project", "status", "PRJ-001"]);
    let line = status
        .lines()
        .find(|l| l.starts_with("Status: approved (pausado em "))
        .unwrap_or_else(|| panic!("{status}"));
    assert!(line.ends_with(": prioridade mudou)"), "{line}");
    let (_, list, _) = vostok(&project, &["project", "list"]);
    assert!(list.contains("| approved (pausado) |"), "{list}");

    set_project_line(&project, "PRJ-001", "status:", "status: closed");
    let (_, status, _) = vostok(&project, &["project", "status", "PRJ-001"]);
    assert!(status.lines().any(|l| l == "Status: closed"), "{status}");
    assert!(!status.contains("pausado"), "{status}");
    let (_, list, _) = vostok(&project, &["project", "list"]);
    assert!(!list.contains("(pausado)"), "{list}");
}

#[test]
fn pause_refuses_a_project_with_an_active_aval() {
    let (project, version) = clear_with_version();
    let args = [
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--versao",
        &version,
        "--motivo",
        "conduza",
    ];
    let (code, out, err) = conduct(&project, &args);
    assert_eq!(code, 0, "{out}{err}");
    let before = estado(&project);

    let (code, _, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("vostok project autonomy revoke PRJ-001"),
        "{err}"
    );
    assert_eq!(estado(&project), before);
}

#[test]
fn conduct_grant_refuses_a_paused_project() {
    let (project, version) = clear_with_version();
    let (code, out, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 0, "{out}{err}");
    let before = estado(&project);

    let args = [
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--versao",
        &version,
        "--motivo",
        "conduza",
    ];
    let (code, _, err) = conduct(&project, &args);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("vostok project resume PRJ-001"), "{err}");
    assert_eq!(estado(&project), before);
}

#[test]
fn project_autonomy_grant_refuses_a_paused_project() {
    let (project, _) = clear_with_version();
    let (code, out, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 0, "{out}{err}");
    let before = estado(&project);

    let (code, _, err) = vostok(&project, &PROJECT_GRANT);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("vostok project resume PRJ-001"), "{err}");
    assert_eq!(estado(&project), before);
}

#[test]
fn pause_refuses_a_project_already_paused() {
    let project = approved_project();
    vostok(&project, &PAUSE);
    let before = estado(&project);

    let (code, _, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("já está pausado"), "{err}");
    assert!(err.contains("vostok project resume PRJ-001"), "{err}");
    assert_eq!(estado(&project), before);
}

#[test]
fn resume_refuses_a_project_not_paused() {
    let project = approved_project();
    let before = estado(&project);

    let (code, _, err) = vostok(&project, &["project", "resume", "PRJ-001"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("não está pausado"), "{err}");
    assert_eq!(estado(&project), before);
}

#[test]
fn pause_refuses_statuses_outside_approved_and_clear() {
    for status in ["draft", "proposed", "closed", "archived"] {
        let project = approved_project();
        set_project_line(&project, "PRJ-001", "status:", &format!("status: {status}"));
        let before = estado(&project);

        let (code, _, err) = vostok(&project, &PAUSE);
        assert_eq!(code, 1, "{status}: {err}");
        assert!(err.contains(&format!("status '{status}'")), "{err}");
        assert_eq!(estado(&project), before, "{status}");
    }
}

#[test]
fn pause_refuses_a_missing_or_blank_motivo() {
    let project = approved_project();
    let before = estado(&project);

    for args in [
        vec!["project", "pause", "PRJ-001"],
        vec!["project", "pause", "PRJ-001", "--motivo", "   "],
    ] {
        let (code, _, err) = vostok(&project, &args);
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("--motivo"), "{err}");
        assert_eq!(estado(&project), before);
    }
}

#[test]
fn pause_keeps_a_multiline_motivo_in_one_line() {
    let project = approved_project();
    let before = estado(&project);

    let args = [
        "project",
        "pause",
        "PRJ-001",
        "--motivo",
        "prioridade\nmudou \"de novo\"",
    ];
    let (code, out, err) = vostok(&project, &args);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        estado(&project).contains("paused_reason: \"prioridade mudou \\\"de novo\\\"\"\n"),
        "{}",
        estado(&project)
    );

    vostok(&project, &["project", "resume", "PRJ-001"]);
    assert_eq!(estado(&project), before);
}

#[test]
fn status_change_keeps_the_pause() {
    let project = Project::new();
    clear_project(&project);
    let (code, out, err) = vostok(&project, &PAUSE);
    assert_eq!(code, 0, "{out}{err}");

    let correlation = project_dir(&project, "PRJ-001").join("correlacao.md");
    let text = fs::read_to_string(&correlation).unwrap();
    fs::write(
        &correlation,
        text.replace("API de relatório", "API alterada"),
    )
    .unwrap();
    vostok(&project, &["project", "status", "PRJ-001"]);

    let state = estado(&project);
    assert!(state.contains("status: approved\n"), "{state}");
    assert!(state.contains("paused_at: "), "{state}");
    assert!(
        state.contains("paused_reason: \"prioridade mudou\"\n"),
        "{state}"
    );
}
