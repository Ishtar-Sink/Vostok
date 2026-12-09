//! Testes da validação e do registro do detalhamento (SPEC-109, TASK-03).

mod common;

use common::detail_fixture::*;

fn state_value(text: &str, key: &str) -> String {
    text.lines()
        .find(|line| line.starts_with(&format!("{key}:")))
        .unwrap_or_default()
        .to_string()
}

fn history_rows(record: &str) -> usize {
    let Some(start) = record.find("Histórico de ajustes") else {
        return 0;
    };
    record[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with('|') && !line.contains("---") && !line.starts_with("| #"))
        .count()
}

#[test]
fn detail_validate_matches_the_plan_validation() {
    let project = six_task_project();
    set_config(&project, "detail_by_dependency", "false");
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    for (id, covers) in [
        ("TASK-02", "RF-02"),
        ("TASK-03", "RF-03"),
        ("TASK-04", "RF-04"),
        ("TASK-05", "RF-05"),
        ("TASK-06", "RF-06"),
    ] {
        fill_task(&project, id, covers);
    }
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-03/criterios.md",
        "### Concluída quando\n\n- O critério sem checkbox.\n",
    );
    let (ok, _, plan_err) = run(&project, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok);
    let line = plan_err
        .lines()
        .map(|line| line.trim_start_matches("- "))
        .find(|line| line.starts_with("TASK-03: 'Concluída quando'"))
        .unwrap_or_else(|| panic!("{plan_err}"))
        .to_string();
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(!ok);
    assert!(stderr.contains(&line), "{stderr}\n---\n{line}");
    assert!(!stderr.contains("status"), "{stderr}");
}

#[test]
fn detail_validate_refuses_variables_and_accepts_the_filled_task() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(!ok);
    assert!(
        stderr.contains("TASK-03: variável sem preencher"),
        "{stderr}"
    );
    fill_task(&project, "TASK-03", "RF-03");
    let (ok, stdout, stderr) = run(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(ok, "{stderr}");
    assert!(stdout.contains("Tarefas válidas: TASK-03"), "{stdout}");
}

#[test]
fn detail_record_writes_hash_and_line_without_adjustment() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_config(&project, "detail_single_pass", "[]");
    set_config(&project, "detail_model_by_profile", "false");
    fill_task(&project, "TASK-03", "RF-03");
    let before = state_value(
        &task_file(&project, "TASK-03", "estado.yml"),
        "content_hash",
    );
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-03"],
    );
    assert!(ok, "{stderr}");
    let record = task_file(&project, "TASK-03", "registro.md");
    assert!(
        record.contains(
            "| detalhamento | pending | arquiteto, engenheiro, qa-lead; modelo o mais capaz |"
        ),
        "{record}"
    );
    assert_eq!(history_rows(&record), 0, "{record}");
    let state = task_file(&project, "TASK-03", "estado.yml");
    assert!(state.contains("\nadjustments: 0\n"), "{state}");
    assert_ne!(state_value(&state, "content_hash"), before);
    let (ok, _, stderr) = run(
        &project,
        &["task", "approve", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(ok, "{stderr}");
}

#[test]
fn detail_record_refuses_an_already_detailed_task() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    fill_task(&project, "TASK-03", "RF-03");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-03"],
    );
    assert!(ok, "{stderr}");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-03"],
    );
    assert!(!ok);
    assert!(stderr.contains("já foi detalhada"), "{stderr}");
    assert!(stderr.contains("adjust-task"), "{stderr}");
}

#[test]
fn detail_record_early_needs_the_flag() {
    let project = planned_six_tasks();
    fill_task(&project, "TASK-03", "RF-03");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-03"],
    );
    assert!(!ok);
    assert!(stderr.contains("TASK-01 (pending)"), "{stderr}");
    assert!(stderr.contains("--antecipado"), "{stderr}");
    assert!(!task_file(&project, "TASK-03", "registro.md").contains("detalhamento"));
    let (ok, _, stderr) = run(
        &project,
        &[
            "task",
            "detail",
            "record",
            "SPEC-001",
            "TASK-03",
            "--antecipado",
        ],
    );
    assert!(ok, "{stderr}");
    let record = task_file(&project, "TASK-03", "registro.md");
    assert!(
        record.contains("| detalhamento antecipado | pending | dependências pendentes: TASK-01 |"),
        "{record}"
    );
}

#[test]
fn detail_record_blocked_dependency_needs_the_flag() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "blocked");
    fill_task(&project, "TASK-03", "RF-03");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-03"],
    );
    assert!(!ok);
    assert!(stderr.contains("TASK-01 (blocked)"), "{stderr}");
    assert!(stderr.contains("--antecipado"), "{stderr}");
}

#[test]
fn detail_record_refuses_a_spec_not_planned() {
    let project = six_task_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    let (ok, _, stderr) = run(
        &project,
        &["task", "detail", "record", "SPEC-001", "TASK-01"],
    );
    assert!(!ok);
    assert!(stderr.contains("'planned'"), "{stderr}");
}

fn partial_project() -> common::Project {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    fill_task(&project, "TASK-03", "RF-03");
    project
}

fn validate_task(project: &common::Project, id: &str) -> (bool, String) {
    let (ok, stdout, stderr) = run(project, &["task", "detail", "validate", "SPEC-001", id]);
    (ok, format!("{stdout}\n---\n{stderr}"))
}

#[test]
fn detail_partial_lists_the_files_with_variables() {
    let project = partial_project();
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-03/verificacao.md",
        &format!("### Baseline\n\n{}{{TASK_BASELINE}}\n", "#"),
    );
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-03/criterios.md",
        &format!("### Concluída quando\n\n{}{{TASK_DONE}}\n", "#"),
    );
    let (ok, stdout, stderr) = run(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(!ok, "{stdout}\n{stderr}");
    assert!(
        stdout
            .lines()
            .any(|line| line == "Parcial: TASK-03: verificacao.md, criterios.md"),
        "{stdout}\n{stderr}"
    );
}

#[test]
fn detail_partial_names_only_the_files_still_open() {
    let project = partial_project();
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-03/tecnico.md",
        &format!("{}{{TASK_TECHNICAL}}\n", "#"),
    );
    let (ok, stdout, stderr) = run(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-03"],
    );
    assert!(!ok, "{stdout}\n{stderr}");
    assert!(
        stdout
            .lines()
            .any(|line| line == "Parcial: TASK-03: tecnico.md"),
        "{stdout}\n{stderr}"
    );
}

#[test]
fn detail_partial_is_absent_in_a_complete_task() {
    let project = partial_project();
    let (ok, output) = validate_task(&project, "TASK-03");
    assert!(ok, "{output}");
    assert!(!output.contains("Parcial:"), "{output}");
    let (ok, output) = validate_task(&project, "TASK-04");
    assert!(!ok, "{output}");
    assert!(
        output.lines().any(|line| line
            == "Parcial: TASK-04: execucao.md, verificacao.md, criterios.md, executivo.md, tecnico.md"),
        "{output}"
    );
}
