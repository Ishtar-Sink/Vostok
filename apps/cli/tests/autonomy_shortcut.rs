//! Testes dos atalhos `vostok spec autonomy` e `vostok project autonomy` do `vostok conduct`:
//! gravam o aval novo, mantêm a saída de hoje e avisam que estão obsoletos (SPEC-103, RF-29).

mod aval;
mod common;

use std::fs;

use aval::{
    clear_project, conduct, conduct_grant, project_dir, snapshot, spec_grant, state_text,
    write_spec, write_task,
};
use common::Project;

const SPEC_GRANT: [&str; 8] = [
    "spec",
    "autonomy",
    "grant",
    "SPEC-001",
    "--ate",
    "implemented",
    "--motivo",
    "conduza",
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

/// Roda `vostok <args>` e devolve o código, a saída padrão e a de erro.
fn vostok(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// O texto da spec refinada cujo arquivo começa com `<id>-`.
fn spec_text(project: &Project, id: &str) -> String {
    let folder = project.harness().join("work/specs/refined");
    let prefix = format!("{id}-");
    let file = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix))
        })
        .unwrap_or_else(|| panic!("spec {id} não encontrada em {}", folder.display()));
    fs::read_to_string(file).unwrap()
}

fn has_plan(text: &str) -> bool {
    text.lines()
        .any(|line| line.starts_with("  plano: ") && line != "  plano: null")
}

#[test]
fn spec_autonomy_grant_records_the_plan_and_warns_obsolete() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");

    let (code, out, err) = vostok(&project, &SPEC_GRANT);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        out,
        "Aval de condução autônoma gravado na SPEC-001: desde refined, até implemented. Vale só para a SPEC-001.\n"
    );
    assert_eq!(
        err,
        "Aviso: vostok spec autonomy grant está obsoleto; use vostok conduct propose SPEC-001 e vostok conduct grant SPEC-001 --versao <v>.\n"
    );
    let text = spec_text(&project, "SPEC-001");
    assert!(has_plan(&text), "{text}");

    let before = snapshot(&project);
    let (code, out, err) = vostok(&project, &SPEC_GRANT);

    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("revogue antes com vostok spec autonomy revoke SPEC-001"),
        "{err}"
    );
    assert!(!err.contains("Aviso:"), "{err}");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn spec_autonomy_revoke_cascades_to_the_task_aval() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    spec_grant(&project, "SPEC-001", "implemented");
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    let revoke = ["spec", "autonomy", "revoke", "SPEC-001", "--motivo", "pare"];

    let (code, out, err) = vostok(&project, &revoke);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, "Aval da SPEC-001 revogado.\n");
    let (code, out, _) = conduct(&project, &["status", "SPEC-001/TASK-01"]);
    assert_eq!(code, 1, "{out}");
    let task_state = state_text(&project, "SPEC-001", "TASK-01");
    assert!(
        task_state.contains("revogado_motivo: \"pare\""),
        "{task_state}"
    );

    let (code, out, err) = vostok(&project, &revoke);

    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("a SPEC-001 não está sob o aval"), "{err}");
}

#[test]
fn project_autonomy_grant_records_pai_and_warns_obsolete() {
    let project = Project::new();
    clear_project(&project);

    let (code, out, err) = vostok(&project, &PROJECT_GRANT);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        out.lines().next().unwrap_or_default(),
        "Aval do projeto gravado no PRJ-001: até implemented, para 2 specs filhas: SPEC-001, SPEC-002."
    );
    assert_eq!(
        err,
        "Aviso: vostok project autonomy grant está obsoleto; use vostok conduct propose PRJ-001 e vostok conduct grant PRJ-001 --versao <v>.\n"
    );
    let state = fs::read_to_string(project_dir(&project, "PRJ-001").join("estado.yml")).unwrap();
    assert!(has_plan(&state), "{state}");
    for id in ["SPEC-001", "SPEC-002"] {
        let text = spec_text(&project, id);
        assert!(text.lines().any(|line| line == "  pai: PRJ-001"), "{text}");
    }
}

#[test]
fn project_autonomy_revoke_lists_only_the_child_specs() {
    let project = Project::new();
    clear_project(&project);
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    let (code, out, err) = vostok(&project, &PROJECT_GRANT);
    assert_eq!(code, 0, "{out}{err}");
    conduct_grant(&project, "SPEC-001/TASK-01", "done");

    let (code, out, err) = vostok(
        &project,
        &[
            "project", "autonomy", "revoke", "PRJ-001", "--motivo", "pare",
        ],
    );

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        out,
        "Aval do PRJ-001 revogado; specs filhas revogadas: SPEC-001, SPEC-002.\n"
    );
    assert!(!out.contains("TASK-01"), "{out}");
    let (code, out, _) = conduct(&project, &["status", "SPEC-001/TASK-01"]);
    assert_eq!(code, 1, "{out}");
    let task_state = state_text(&project, "SPEC-001", "TASK-01");
    assert!(
        task_state.contains("revogado_motivo: \"pare\""),
        "{task_state}"
    );
}
