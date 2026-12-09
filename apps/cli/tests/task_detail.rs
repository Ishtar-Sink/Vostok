//! Testes da aprovação do plano com o detalhamento por dependências (SPEC-109, TASK-01).

mod common;

use common::detail_fixture::*;
use common::Project;

fn lines_starting(text: &str, prefix: &str) -> usize {
    text.lines().filter(|line| line.starts_with(prefix)).count()
}

fn task_hash(project: &Project, id: &str) -> String {
    task_file(project, id, "estado.yml")
        .lines()
        .find(|line| line.starts_with("content_hash:"))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn detail_plan_validate_requires_only_the_roots() {
    let project = six_task_project();
    let (ok, _, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok, "{stderr}");
    assert!(lines_starting(&stderr, "- TASK-01:") > 0, "{stderr}");
    assert!(lines_starting(&stderr, "- TASK-02:") > 0, "{stderr}");
    for id in ["TASK-03", "TASK-04", "TASK-05", "TASK-06"] {
        assert_eq!(lines_starting(&stderr, &format!("- {id}:")), 0, "{stderr}");
    }
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    let (ok, stdout, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("Tarefas de SPEC-001 válidas"), "{stdout}");
}

#[test]
fn detail_plan_mark_planned_hashes_only_the_detailed() {
    let project = six_task_project();
    let before: Vec<String> = SIX_IDS
        .iter()
        .map(|id| task_file(&project, id, "estado.yml"))
        .collect();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    let (ok, _, stderr) = run(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    assert!(ok, "{stderr}");
    let spec = std::fs::read_to_string(
        project
            .root()
            .join("vostok/work/specs/refined/SPEC-001-exemplo.md"),
    )
    .unwrap();
    assert!(spec.contains("\nstatus: planned\n"), "{spec}");
    let changed = SIX_IDS
        .iter()
        .zip(&before)
        .filter(|(id, old)| task_file(&project, id, "estado.yml") != **old)
        .count();
    assert_eq!(changed, 2);
    assert!(!task_hash(&project, "TASK-01").is_empty());
    for (index, id) in SIX_IDS.iter().enumerate().skip(2) {
        let state = task_file(&project, id, "estado.yml");
        assert_eq!(state, before[index], "{id}");
        assert!(state.contains("\nstatus: pending\n"), "{state}");
        assert!(task_file(&project, id, "execucao.md").contains("#{TASK_READ}"));
    }
}

#[test]
fn detail_plan_key_off_refuses_like_before() {
    let project = six_task_project();
    set_config(&project, "detail_by_dependency", "false");
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    let (ok, _, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok);
    assert!(
        stderr.contains("Em detalhamento: 4 tarefas só com variáveis sem preencher"),
        "{stderr}"
    );
    for id in ["TASK-03", "TASK-04", "TASK-05", "TASK-06"] {
        assert!(lines_starting(&stderr, &format!("- {id}:")) > 0, "{stderr}");
    }
    set_config(&project, "detail_by_dependency", "true");
    let (ok, _, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(ok, "{stderr}");
}

fn extension_project() -> Project {
    let project = Project::new();
    spec_with_status(
        &project,
        "planned",
        DETAIL_SPEC,
        &[
            ("TASK-01", "done", "RF-01, CT-01", "1"),
            ("TASK-02", "approved", "RF-02", "1"),
        ],
    );
    let ids = ["TASK-03", "TASK-04", "TASK-05", "TASK-06"];
    let rows = [
        extension_row("TASK-03", "TASK-01", "RF-03"),
        extension_row("TASK-04", "TASK-03", "RF-04"),
        extension_row("TASK-05", "-", "RF-05"),
        extension_row("TASK-06", "-", "RF-06"),
    ]
    .join("\n");
    extension_plan(
        &project,
        &rows,
        &extension_facts(&ids),
        &extension_components(&ids),
    );
    score(&project);
    create_tasks(&project);
    project
}

#[test]
fn detail_plan_extension_requires_tasks_with_done_dependencies() {
    let project = extension_project();
    let (ok, _, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok);
    for id in ["TASK-03", "TASK-05", "TASK-06"] {
        assert!(lines_starting(&stderr, &format!("- {id}:")) > 0, "{stderr}");
    }
    assert_eq!(lines_starting(&stderr, "- TASK-04:"), 0, "{stderr}");
    fill_task(&project, "TASK-03", "RF-03");
    fill_task(&project, "TASK-05", "RF-05");
    fill_task(&project, "TASK-06", "RF-06");
    let (ok, stdout, stderr) = run(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    assert!(ok, "{stderr}");
    assert!(
        stdout.contains("Tarefas novas de SPEC-001 aprovadas"),
        "{stdout}"
    );
    assert!(task_file(&project, "TASK-04", "execucao.md").contains("#{TASK_READ}"));
}

#[test]
fn detail_plan_without_dependencies_requires_all() {
    let project = two_roots_project();
    let config = std::fs::read_to_string(project.harness().join("config/tasks.yml")).unwrap();
    assert!(config
        .lines()
        .any(|line| line == "detail_by_dependency: true"));
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    let (ok, _, stderr) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok);
    assert!(lines_starting(&stderr, "- TASK-02:") > 0, "{stderr}");
}

#[test]
fn detail_config_distributed_keys() {
    let project = Project::new();
    let config = std::fs::read_to_string(project.harness().join("config/tasks.yml")).unwrap();
    for expected in [
        "detail_by_dependency: true",
        "detail_single_pass: [mecanica, padrao]",
        "detail_model_by_profile: true",
    ] {
        assert!(config.lines().any(|line| line == expected), "{expected}");
    }
}
