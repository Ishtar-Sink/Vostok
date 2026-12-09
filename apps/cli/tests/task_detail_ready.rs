//! Testes de `vostok task detail ready` e `brief` (SPEC-109, TASK-02).

mod common;

use common::detail_fixture::*;

const READY: [&str; 4] = ["task", "detail", "ready", "SPEC-001"];

fn brief_args(task: &'static str) -> [&'static str; 5] {
    ["task", "detail", "brief", "SPEC-001", task]
}

#[test]
fn detail_ready_lists_tasks_with_done_dependencies() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    let (ok, stdout, stderr) = run(&project, &READY);
    assert!(ok, "{stderr}");
    for line in [
        "Prontas para detalhar em SPEC-001:",
        "- TASK-03 (padrao): depende de TASK-01 (done)",
        "A detalhar, esperando dependências:",
        "- TASK-04: TASK-02 (pending)",
        "- TASK-05: TASK-03 (pending)",
        "- TASK-06: TASK-04 (pending)",
    ] {
        assert!(
            stdout.lines().any(|found| found == line),
            "{line}\n{stdout}"
        );
    }
    assert!(!stdout.contains("- TASK-01"), "{stdout}");
    assert!(!stdout.contains("- TASK-02"), "{stdout}");
}

#[test]
fn detail_ready_blocked_holds_only_its_dependents() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_status(&project, "TASK-02", "blocked");
    let (ok, stdout, stderr) = run(&project, &READY);
    assert!(ok, "{stderr}");
    for line in [
        "- TASK-03 (padrao): depende de TASK-01 (done)",
        "- TASK-04: TASK-02 (blocked)",
    ] {
        assert!(
            stdout.lines().any(|found| found == line),
            "{line}\n{stdout}"
        );
    }
}

#[test]
fn detail_ready_none_ready_says_so_and_exits_zero() {
    let project = planned_six_tasks();
    let (ok, stdout, stderr) = run(&project, &READY);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout.lines().next(),
        Some("Nenhuma tarefa pronta para detalhar."),
        "{stdout}"
    );
    assert!(
        stdout
            .lines()
            .any(|line| line == "- TASK-03: TASK-01 (pending)"),
        "{stdout}"
    );
}

#[test]
fn detail_ready_early_detailed_dependency_does_not_free() {
    let project = planned_six_tasks();
    fill_task(&project, "TASK-03", "RF-03");
    set_status(&project, "TASK-01", "done");
    let (ok, stdout, stderr) = run(&project, &READY);
    assert!(ok, "{stderr}");
    assert!(!stdout.contains("- TASK-03 ("), "{stdout}");
    assert!(
        stdout
            .lines()
            .any(|line| line == "- TASK-05: TASK-03 (pending)"),
        "{stdout}"
    );
}

#[test]
fn detail_ready_old_spec_has_nothing_to_detail() {
    let project = six_task_project();
    for (id, covers) in [
        ("TASK-01", "RF-01, CT-01"),
        ("TASK-02", "RF-02"),
        ("TASK-03", "RF-03"),
        ("TASK-04", "RF-04"),
        ("TASK-05", "RF-05"),
        ("TASK-06", "RF-06"),
    ] {
        fill_task(&project, id, covers);
    }
    let (ok, _, stderr) = run(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    assert!(ok, "{stderr}");
    let (ok, stdout, stderr) = run(&project, &READY);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "Nenhuma tarefa pronta para detalhar.\n");
    let (ok, _, stderr) = run(
        &project,
        &["task", "approve", "approve", "SPEC-001", "TASK-01"],
    );
    assert!(ok, "{stderr}");
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(
        state.lines().any(|line| line == "status: approved"),
        "{state}"
    );
}

#[test]
fn detail_brief_trio_and_most_capable_model() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_state(&project, "TASK-03", "profile", "mecanica");
    set_config(&project, "detail_single_pass", "[]");
    set_config(&project, "detail_model_by_profile", "false");
    let (ok, stdout, stderr) = run(&project, &brief_args("TASK-03"));
    assert!(ok, "{stderr}");
    for line in [
        "Tarefa: TASK-03 (mecanica)",
        "Personas: arquiteto, engenheiro, qa-lead",
        "Modelo do detalhamento: o mais capaz",
        "Contexto: TASK-01 (done)",
        "Comando de contexto: vostok context load --skill approve-plan --persona arquiteto --persona engenheiro --persona qa-lead",
    ] {
        assert!(stdout.lines().any(|found| found == line), "{line}\n{stdout}");
    }
}

#[test]
fn detail_brief_single_pass_and_profile_model() {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    set_state(&project, "TASK-03", "profile", "mecanica");
    set_state(&project, "TASK-04", "profile", "julgamento");
    set_config(&project, "detail_single_pass", "[mecanica, padrao]");
    set_config(&project, "detail_model_by_profile", "true");
    let (ok, stdout, stderr) = run(&project, &brief_args("TASK-03"));
    assert!(ok, "{stderr}");
    for line in [
        "Personas: engenheiro (passada única)",
        "Modelo do detalhamento: perfil mecanica (haiku)",
    ] {
        assert!(
            stdout.lines().any(|found| found == line),
            "{line}\n{stdout}"
        );
    }
    let (ok, stdout, stderr) = run(&project, &brief_args("TASK-04"));
    assert!(ok, "{stderr}");
    for line in [
        "Personas: arquiteto, engenheiro, qa-lead",
        "Modelo do detalhamento: perfil julgamento (opus)",
        "Contexto: TASK-02 (pending)",
    ] {
        assert!(
            stdout.lines().any(|found| found == line),
            "{line}\n{stdout}"
        );
    }
}

#[test]
fn detail_brief_refuses_unknown_single_pass_profile() {
    let project = planned_six_tasks();
    set_config(&project, "detail_single_pass", "[rapida]");
    let (ok, _, stderr) = run(&project, &brief_args("TASK-03"));
    assert!(!ok, "{stderr}");
    assert!(stderr.contains("'rapida'"), "{stderr}");
    assert!(stderr.contains("mecanica, padrao, julgamento"), "{stderr}");
}
