//! Testes do `vostok conduct next`, `status` e `revoke`: o passo seguinte, o fim no ate e a revogação (SPEC-103).

mod aval;
mod common;

use std::fs;

use aval::{
    clear_project, commit_all, conduct, conduct_grant, git_init, set_task_status, snapshot,
    spec_grant, state_text, write_spec, write_task,
};
use common::Project;

const TASK: &str = "SPEC-001/TASK-01";

/// Spec `SPEC-001` em planned e a tarefa `TASK-01` em pending, com o aval da tarefa até `ate`.
fn task_under_aval(detailed: bool, ate: &str) -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "pending", detailed);
    conduct_grant(&project, TASK, ate);
    project
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

#[test]
fn conduct_next_task_follows_the_gates_until_done() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    git_init(&project);
    conduct_grant(&project, TASK, "done");

    let cases = [
        ("pending", "approve-task"),
        ("approved", "execute-task"),
        ("executed", "finish-task"),
    ];
    for (status, skill) in cases {
        set_task_status(&project, "SPEC-001", "TASK-01", status);
        let (code, out, err) = conduct(&project, &["next", TASK]);
        assert_eq!(code, 0, "{status}: {out}{err}");
        assert_eq!(
            first_line(&out),
            format!("Próximo: {skill} SPEC-001 TASK-01")
        );
    }
    set_task_status(&project, "SPEC-001", "TASK-01", "done");
    fs::create_dir_all(project.root().join("src")).unwrap();
    fs::write(project.root().join("src/a.rs"), "fn a() {}\n").unwrap();
    let (code, out, err) = conduct(&project, &["next", TASK]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(first_line(&out), "Próximo: approve-commit SPEC-001 TASK-01");

    commit_all(&project);
    let (code, out, _) = conduct(&project, &["next", TASK]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("Parar: "), "{out}");
    let state = state_text(&project, "SPEC-001", "TASK-01");
    assert!(state.contains("revogado_motivo: \"fim no ate:"), "{state}");
}

#[test]
fn conduct_next_task_to_detail_returns_adjust_task() {
    let project = task_under_aval(false, "done");

    let (code, out, err) = conduct(&project, &["next", TASK]);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(first_line(&out), "Próximo: adjust-task SPEC-001 TASK-01");
}

#[test]
fn conduct_next_project_returns_the_first_wave_spec() {
    let project = Project::new();
    clear_project(&project);
    conduct_grant(&project, "PRJ-001", "implemented");

    let (code, out, err) = conduct(&project, &["next", "PRJ-001"]);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(first_line(&out), "Próximo: approve-spec SPEC-001");
}

#[test]
fn conduct_next_at_executed_ends_the_aval() {
    let project = task_under_aval(true, "executed");
    set_task_status(&project, "SPEC-001", "TASK-01", "executed");

    let (code, out, _) = conduct(&project, &["next", TASK]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("Parar: "), "{out}");

    let (code, out, _) = conduct(&project, &["status", TASK]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with("O aval de SPEC-001/TASK-01 terminou:"),
        "{out}"
    );
}

#[test]
fn conduct_next_stops_on_an_unreadable_state() {
    let project = task_under_aval(true, "done");
    let path = project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01/estado.yml");
    let text = fs::read_to_string(&path).unwrap();
    let broken: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("  data:"))
        .collect();
    fs::write(&path, format!("{}\n", broken.join("\n"))).unwrap();
    let before = snapshot(&project);

    let (code, out, _) = conduct(&project, &["next", TASK]);

    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with("Parar: não foi possível ler SPEC-001/TASK-01: "),
        "{out}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn conduct_next_stops_on_an_unknown_status() {
    let project = task_under_aval(true, "done");
    set_task_status(&project, "SPEC-001", "TASK-01", "estranho");

    let (code, out, _) = conduct(&project, &["next", TASK]);

    assert_eq!(code, 1, "{out}");
    assert_eq!(
        first_line(&out),
        "Parar: a TASK-01 tem status desconhecido: \"estranho\""
    );
}

#[test]
fn conduct_next_of_a_spec_matches_spec_autonomy_next() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    spec_grant(&project, "SPEC-001", "implemented");

    let expected = project
        .vostok()
        .args(["spec", "autonomy", "next", "SPEC-001"])
        .output()
        .unwrap();
    let (code, out, _) = conduct(&project, &["next", "SPEC-001"]);

    assert_eq!(code, expected.status.code().unwrap());
    assert_eq!(out, String::from_utf8(expected.stdout).unwrap());
    assert!(out.starts_with("Próximo: "), "{out}");
}

#[test]
fn conduct_status_exits_0_only_with_the_aval_active() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    conduct_grant(&project, "SPEC-001", "implemented");

    let (code, out, _) = conduct(&project, &["status", "SPEC-001"]);
    assert_eq!(code, 0, "{out}");
    let prefix = "Aval ativo: spec SPEC-001 desde refined até implemented; pai: nenhum; regra ";
    assert!(out.starts_with(prefix), "{out}");

    let (code, out, err) = conduct(&project, &["revoke", "SPEC-001", "--motivo", "pare"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, _) = conduct(&project, &["status", "SPEC-001"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("Sem aval ativo: "), "{out}");
}

#[test]
fn conduct_revoke_cascades_to_the_task_child() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    conduct_grant(&project, "SPEC-001", "implemented");
    conduct_grant(&project, TASK, "done");
    assert!(state_text(&project, "SPEC-001", "TASK-01").contains("  pai: SPEC-001\n"));

    let (code, out, err) = conduct(&project, &["revoke", "SPEC-001", "--motivo", "pare"]);

    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        first_line(&out),
        "Aval de SPEC-001 revogado; avais filhos revogados: SPEC-001/TASK-01."
    );
    for id in ["SPEC-001", TASK] {
        let (code, out, _) = conduct(&project, &["status", id]);
        assert_eq!(code, 1, "{id}: {out}");
    }
}

#[test]
fn conduct_revoke_without_an_aval_is_refused() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "refined");
    let before = snapshot(&project);

    let (code, _, err) = conduct(&project, &["revoke", "SPEC-001", "--motivo", "pare"]);

    assert_eq!(code, 1);
    assert!(
        err.starts_with("Erro: ") && err.contains("SPEC-001"),
        "{err}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn conduct_status_reads_the_published_format() {
    let project = Project::new();
    clear_project(&project);
    project
        .vostok()
        .args([
            "project",
            "autonomy",
            "grant",
            "PRJ-001",
            "--ate",
            "implemented",
            "--motivo",
            "vai",
        ])
        .assert()
        .success();

    let (code, out, err) = conduct(&project, &["status", "SPEC-001"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("pai: PRJ-001"), "{out}");
    let (code, out, err) = conduct(&project, &["status", "PRJ-001"]);
    assert_eq!(code, 0, "{out}{err}");
    for id in ["PRJ-001", "SPEC-001"] {
        let (code, out, err) = conduct(&project, &["next", id]);
        assert_eq!(code, 0, "{id}: {out}{err}");
        assert_eq!(
            out.lines()
                .filter(|line| line.starts_with("Próximo: "))
                .count(),
            1,
            "{out}"
        );
    }
}
