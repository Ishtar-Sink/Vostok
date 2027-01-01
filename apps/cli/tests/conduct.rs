//! Testes do `vostok conduct propose` e `grant`: candidatos, plano com versão e gravação do aval (SPEC-103).

mod aval;
mod common;

use std::fs;

use aval::{
    clear_project, conduct, conduct_grant, grant_task, project_dir, propose_version, snapshot,
    spec_grant, state_text, task_project, version_of, write_spec, write_task,
};
use common::Project;

#[test]
fn conduct_propose_without_id_lists_the_task_before_the_spec() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "in_progress", true);
    write_spec(&project, "SPEC-002", "refined");
    spec_grant(&project, "SPEC-002", "implemented");

    let (code, out, err) = conduct(&project, &["propose"]);

    assert_eq!(code, 0, "{out}{err}");
    let lines = out.lines().collect::<Vec<_>>();
    let start = lines
        .iter()
        .position(|line| *line == "Candidatos:")
        .unwrap();
    assert_eq!(
        lines[start + 1],
        "1. tarefa SPEC-001/TASK-01 (in_progress) até done (sugerida)"
    );
    assert_eq!(
        lines[start + 2],
        "2. spec SPEC-002 (refined) até implemented"
    );
    let plan = lines.iter().position(|line| *line == "Plano:").unwrap();
    assert!(plan > start + 2, "{out}");
    assert_eq!(lines[plan + 1], "- Nível: task");
    assert_eq!(lines[plan + 2], "- ID: SPEC-001/TASK-01");
    assert!(
        lines.iter().any(|line| line.starts_with("Versão: ")),
        "{out}"
    );
}

#[test]
fn conduct_propose_twice_prints_the_same_text() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "in_progress", true);
    write_spec(&project, "SPEC-003", "approved");

    let first = conduct(&project, &["propose"]);
    let second = conduct(&project, &["propose"]);

    assert_eq!(first.0, 0, "{}", first.2);
    assert_eq!(first, second);
}

#[test]
fn conduct_propose_without_candidate_exits_1() {
    let project = Project::new();

    let (code, out, _) = conduct(&project, &["propose"]);

    assert_eq!(code, 1, "{out}");
    assert_eq!(
        out.trim_end(),
        "Sem escopo: não há escopo a propor (nenhuma tarefa em andamento, spec em andamento ou projeto em clear)."
    );
}

#[test]
fn conduct_propose_task_plan_has_level_ate_and_gates() {
    let project = task_project();

    let (code, out, err) = conduct(
        &project,
        &["propose", "SPEC-001/TASK-02", "--ate", "executed"],
    );

    assert_eq!(code, 0, "{out}{err}");
    let lines = out.lines().collect::<Vec<_>>();
    for expected in [
        "- Nível: task",
        "- ID: SPEC-001/TASK-02",
        "- Desde: pending",
        "- Até: executed",
        "- Portões: approve-task, execute-task",
        "- Pai: nenhum",
    ] {
        assert!(lines.contains(&expected), "{expected}\n{out}");
    }
    assert!(!out.contains("Candidatos:"), "{out}");
    assert_eq!(version_of(&out).len(), 12);
}

#[test]
fn conduct_propose_refuses_a_task_ate_outside_the_destinations() {
    let project = task_project();

    let (code, out, err) = conduct(
        &project,
        &["propose", "SPEC-001/TASK-02", "--ate", "implemented"],
    );

    assert_eq!(code, 1, "{out}");
    assert!(out.is_empty(), "{out}");
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(err.contains("use um de: approved, executed, done"), "{err}");
}

#[test]
fn conduct_propose_refuses_an_unknown_prefix() {
    let project = Project::new();

    let (code, _, err) = conduct(&project, &["propose", "XYZ-01"]);

    assert_eq!(code, 1);
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(err.contains("XYZ-01"), "{err}");
    assert!(err.contains("PRJ, SPEC, STO, TASK"), "{err}");
}

#[test]
fn conduct_propose_refuses_a_task_in_two_specs() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_spec(&project, "SPEC-002", "planned");
    write_task(&project, "SPEC-001", "TASK-02", "pending", true);
    write_task(&project, "SPEC-002", "TASK-02", "pending", true);

    let (code, _, err) = conduct(&project, &["propose", "TASK-02"]);

    assert_eq!(code, 1);
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(err.contains("SPEC-001, SPEC-002"), "{err}");
    assert!(err.contains("SPEC-NNN/TASK-NN"), "{err}");
}

#[test]
fn conduct_propose_with_an_active_aval_points_to_next() {
    let project = Project::new();
    write_spec(&project, "SPEC-002", "refined");
    spec_grant(&project, "SPEC-002", "implemented");

    let (code, out, err) = conduct(&project, &["propose", "SPEC-002"]);

    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("Versão:"), "{out}");
    assert!(
        out.lines().any(
            |line| line == "Aval ativo: até implemented; siga com vostok conduct run SPEC-002"
        ),
        "{out}"
    );
}

#[test]
fn conduct_grant_with_the_version_records_the_aval() {
    let project = task_project();
    let version = propose_version(&project);

    let (code, out, err) = grant_task(&project, &version, "pode conduzir");

    assert_eq!(code, 0, "{out}{err}");
    let first = out.lines().next().unwrap();
    assert!(
        first.starts_with(
            "Aval gravado: task SPEC-001/TASK-02 desde pending até done; pai: nenhum."
        ),
        "{out}"
    );
    let state = state_text(&project, "SPEC-001", "TASK-02");
    for expected in [
        "autonomy:",
        "  nivel: task",
        "  id: SPEC-001/TASK-02",
        "  desde: pending",
        "  ate: done",
        "  motivo: \"pode conduzir\"",
    ] {
        assert!(
            state.lines().any(|line| line == expected),
            "{expected}\n{state}"
        );
    }
    assert!(state.contains(&format!("  plano: {version}\n")), "{state}");
}

#[test]
fn conduct_grant_refuses_a_changed_version() {
    let project = task_project();
    let version = propose_version(&project);
    write_task(&project, "SPEC-001", "TASK-02", "approved", true);
    let before = snapshot(&project);

    let (code, out, err) = grant_task(&project, &version, "vai");

    assert_eq!(code, 1, "{out}");
    let expected = format!("Erro: a proposta mudou desde a versão {version}");
    assert!(err.starts_with(&expected), "{err}");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn conduct_grant_refuses_an_empty_motivo() {
    let project = task_project();
    let version = propose_version(&project);
    let before = snapshot(&project);

    let (code, _, err) = grant_task(&project, &version, "");

    assert_eq!(code, 1);
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(err.contains("--motivo"), "{err}");
    assert_eq!(snapshot(&project), before);
}

fn assert_block_keys(text: &str, level: &str, id: &str) {
    for key in [
        "nivel",
        "id",
        "desde",
        "ate",
        "pai",
        "plano",
        "regra",
        "motivo",
        "data",
        "revogado",
        "revogado_motivo",
    ] {
        assert!(
            text.lines()
                .any(|line| line.starts_with(&format!("  {key}: "))),
            "{key}\n{text}"
        );
    }
    assert!(
        text.lines().any(|line| line == format!("  nivel: {level}")),
        "{text}"
    );
    assert!(
        text.lines().any(|line| line == format!("  id: {id}")),
        "{text}"
    );
}

#[test]
fn conduct_grant_records_the_same_fields_on_the_three_levels() {
    let project = Project::new();
    clear_project(&project);
    write_spec(&project, "SPEC-003", "planned");
    write_task(&project, "SPEC-003", "TASK-01", "pending", true);

    conduct_grant(&project, "PRJ-001", "implemented");
    conduct_grant(&project, "SPEC-003", "implemented");
    conduct_grant(&project, "SPEC-003/TASK-01", "done");

    let project_state =
        fs::read_to_string(project_dir(&project, "PRJ-001").join("estado.yml")).unwrap();
    assert_block_keys(&project_state, "project", "PRJ-001");
    let spec_file = project.harness().join("work/specs/refined/SPEC-003-x.md");
    assert_block_keys(&fs::read_to_string(spec_file).unwrap(), "spec", "SPEC-003");
    assert_block_keys(
        &state_text(&project, "SPEC-003", "TASK-01"),
        "task",
        "SPEC-003/TASK-01",
    );
    let child = project
        .harness()
        .join("work/specs/refined/SPEC-001-filha-1.md");
    let child = fs::read_to_string(child).unwrap();
    assert_block_keys(&child, "spec", "SPEC-001");
    assert!(
        child.lines().any(|line| line == "  pai: PRJ-001"),
        "{child}"
    );
}

#[test]
fn conduct_grant_refuses_a_task_beyond_the_parent() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    spec_grant(&project, "SPEC-001", "approved");
    let (_, out, _) = conduct(&project, &["propose", "SPEC-001/TASK-01", "--ate", "done"]);
    let version = version_of(&out);
    let before = snapshot(&project);

    let args = [
        "grant",
        "SPEC-001/TASK-01",
        "--ate",
        "done",
        "--versao",
        &version,
        "--motivo",
        "vai",
    ];
    let (code, _, err) = conduct(&project, &args);

    assert_eq!(code, 1);
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(
        err.contains("SPEC-001") && err.contains("approved"),
        "{err}"
    );
    assert_eq!(snapshot(&project), before);
}

#[cfg(unix)]
#[test]
fn conduct_grant_of_the_project_is_atomic() {
    use std::os::unix::fs::PermissionsExt;

    let project = Project::new();
    clear_project(&project);
    let (_, out, _) = conduct(&project, &["propose", "PRJ-001"]);
    let version = version_of(&out);
    let locked = project
        .harness()
        .join("work/specs/refined/SPEC-002-filha-2.md");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o444)).unwrap();
    let before = snapshot(&project);

    let args = [
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--versao",
        &version,
        "--motivo",
        "vai",
    ];
    let (code, _, err) = conduct(&project, &args);

    assert_eq!(code, 1, "{err}");
    assert!(err.starts_with("Erro: "), "{err}");
    assert!(err.contains("SPEC-002-filha-2.md"), "{err}");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn conduct_grant_survives_crlf_and_comment_in_the_rule() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    conduct_grant(&project, "SPEC-001", "implemented");
    let config = project.harness().join("config/autonomy.yml");
    let original = fs::read_to_string(&config).unwrap();
    let with_crlf = format!("{}# depois do aval\n", original).replace('\n', "\r\n");
    fs::write(&config, with_crlf).unwrap();

    let (code, out, _) = conduct(&project, &["status", "SPEC-001"]);
    assert_eq!(code, 0, "{out}");

    fs::write(
        &config,
        original.replace("evidence_review: usuario", "evidence_review: coordenador"),
    )
    .unwrap();
    let (code, out, _) = conduct(&project, &["status", "SPEC-001"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("a regra de confiança mudou"), "{out}");
}

#[test]
fn conduct_propose_output_fits_the_budget_with_many_specs() {
    let project = Project::new();
    for number in 1..=400 {
        write_spec(&project, &format!("SPEC-{number:03}"), "refined");
    }

    let (code, out, err) = conduct(&project, &["propose"]);

    assert_eq!(code, 0, "{err}");
    let last = out.lines().last().unwrap();
    if out.chars().count() <= vostok::output_budget::OUTPUT_LIMIT {
        assert!(
            out.contains("Candidatos:") && out.contains("Versão: "),
            "{last}"
        );
        return;
    }
    assert!(last.starts_with("Saída cortada em "), "{last}");
    assert!(
        last.contains(".txt: continue a leitura na linha "),
        "{last}"
    );
    let dir = project.harness().join(".state/saidas");
    let file = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
    let whole = fs::read_to_string(file).unwrap();
    assert!(whole.contains("Candidatos:") && whole.contains("Versão: "));
}
