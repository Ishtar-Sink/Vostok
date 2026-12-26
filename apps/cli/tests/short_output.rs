//! Formato curto e --detalhe dos comandos de confirmação e da busca na memória (SPEC-106 RF-20 a RF-22).

mod common;

use std::fs;

use common::cancel_fixture::{set_state, write_spec, write_task, TaskSpec};
use common::{failure_stderr, Project};

/// Acrescenta `count` entradas "Comum N" de conhecimento e preenche cada `#{...}` restante com `filler`.
fn knowledge(project: &Project, count: usize, filler: &str) {
    for index in 1..=count {
        let title = format!("Comum {index}");
        project
            .vostok()
            .args(["memory", "add", "knowledge", &title])
            .assert()
            .success();
        let file = project.harness().join("memory/knowledge.md");
        let content = fs::read_to_string(&file).unwrap();
        let filled = content
            .lines()
            .map(|line| match line.find("#{") {
                Some(start) => format!("{}{filler}", &line[..start]),
                None => line.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&file, filled + "\n").unwrap();
    }
}

/// Saída (stdout mais stderr) de `spec autonomy next SPEC-001` com `extra` no fim, com código 0.
fn next(project: &Project, extra: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["spec", "autonomy", "next", "SPEC-001"])
        .args(extra)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let mut text = String::from_utf8(output.stdout).unwrap();
    text.push_str(&String::from_utf8(output.stderr).unwrap());
    text
}

fn done_tasks(project: &Project) {
    write_spec(project, "planned");
    for id in ["TASK-01", "TASK-02"] {
        write_task(
            project,
            &TaskSpec {
                id,
                status: "done",
                depends_on: &[],
                closes_after: &[],
                covers: &["RF-01"],
            },
        );
    }
}

#[test]
fn short_task_approve_validate_lists_one_line_per_problem() {
    let project = Project::new();
    done_tasks(&project);
    let short = failure_stderr(project.vostok().args([
        "task", "approve", "validate", "SPEC-001", "TASK-01", "TASK-02",
    ]));
    let lines: Vec<&str> = short.lines().collect();
    assert_eq!(lines.len(), 3, "{short}");
    assert_eq!(
        lines[0],
        "Erro: as tarefas de SPEC-001 não podem ser aprovadas; problemas: 2 em 2 tarefas; rode de novo com --detalhe para o texto inteiro."
    );
    for id in ["TASK-01", "TASK-02"] {
        let line = format!(
            "- {id} vostok/work/tasks/SPEC-001/{id}: status 'done'; só tarefas com status 'pending' são aprovadas"
        );
        assert!(lines.contains(&line.as_str()), "{short}");
    }
    let detail = failure_stderr(project.vostok().args([
        "task",
        "approve",
        "validate",
        "SPEC-001",
        "TASK-01",
        "TASK-02",
        "--detalhe",
    ]));
    assert!(
        detail.starts_with(
            "Erro: as tarefas de SPEC-001 não podem ser aprovadas:\nTASK-01: status 'done'; "
        ),
        "{detail}"
    );
    assert!(
        detail.contains("TASK-02: status 'done'; só tarefas com status 'pending' são aprovadas"),
        "{detail}"
    );
}

#[test]
fn short_confirmations_print_the_result_with_counts() {
    let project = Project::new();
    done_tasks(&project);
    let approve = failure_stderr(project.vostok().args([
        "task", "approve", "approve", "SPEC-001", "TASK-01", "TASK-02",
    ]));
    assert!(
        approve.starts_with(
            "Erro: as tarefas de SPEC-001 não podem ser aprovadas; nenhuma foi alterada; problemas: 2 em 2 tarefas"
        ),
        "{approve}"
    );

    let refined = Project::new();
    write_spec(&refined, "refined");
    let validate = failure_stderr(
        refined
            .vostok()
            .args(["spec", "approve", "validate", "SPEC-001"]),
    );
    let mut lines = validate.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with("Erro: a spec SPEC-001 não pode ser aprovada; problemas: "),
        "{validate}"
    );
    for line in lines {
        assert!(
            line.starts_with("- SPEC-001 vostok/work/specs/refined/SPEC-001-exemplo.md: "),
            "{validate}"
        );
    }

    write_task(
        &project,
        &TaskSpec {
            id: "TASK-01",
            status: "pending",
            depends_on: &[],
            closes_after: &[],
            covers: &["RF-01"],
        },
    );
    set_state(&project, "TASK-01", "status", "in_progress");
    let marked = project
        .vostok()
        .args(["task", "mark-criteria", "SPEC-001", "TASK-01", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(marked).unwrap(),
        "Critérios marcados em TASK-01: 1. Total: 1 de 1 marcados.\n"
    );
    let detail = project
        .vostok()
        .args([
            "task",
            "mark-criteria",
            "SPEC-001",
            "TASK-01",
            "1",
            "--detalhe",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(detail).unwrap(),
        "Critérios marcados em TASK-01: 1.\n"
    );

    let stopped = |extra: &[&str]| {
        let output = project
            .vostok()
            .args(["spec", "autonomy", "next", "SPEC-001"])
            .args(extra)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    };
    let plain = stopped(&[]);
    assert!(plain.starts_with("Parar: "), "{plain}");
    assert_eq!(plain.lines().count(), 1, "{plain}");
    assert_eq!(plain, stopped(&["--detalhe"]));

    let guided = Project::new();
    write_spec(&guided, "refined");
    guided
        .vostok()
        .args([
            "spec", "autonomy", "grant", "SPEC-001", "--ate", "approved", "--motivo", "conduza",
        ])
        .assert()
        .success();
    next(&guided, &["--detalhe"]);
    next(&guided, &["--detalhe"]);
    let third = next(&guided, &["--detalhe"]);
    assert!(
        third.contains("Próximo: approve-spec SPEC-001\n"),
        "{third}"
    );
    assert!(third.contains("\nMotivo: "), "{third}");
    assert!(third.contains("## Voltas detectadas"), "{third}");
    assert!(
        third.contains("- portao-repetido em portão approve-spec SPEC-001: 3 de 2"),
        "{third}"
    );
    let fourth = next(&guided, &[]);
    let line = |text: &str, prefix: &str| {
        text.lines()
            .find(|line| line.starts_with(prefix))
            .unwrap()
            .to_string()
    };
    assert_eq!(line(&fourth, "Próximo:"), line(&third, "Próximo:"));
    assert_eq!(line(&fourth, "Motivo:"), line(&third, "Motivo:"));
    assert!(fourth.contains("## Voltas detectadas"), "{fourth}");
    assert!(
        fourth.contains("- portao-repetido em portão approve-spec SPEC-001: 4 de 2"),
        "{fourth}"
    );
    for item in fourth.lines().filter(|line| line.starts_with("- ")) {
        assert!(item.chars().count() <= 160, "{item}");
    }
}

#[test]
fn short_memory_search_prints_one_line_per_entry() {
    let project = Project::new();
    knowledge(&project, 3, &"x".repeat(300));
    let short = project
        .vostok()
        .args(["memory", "search", "all", "comum"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let short = String::from_utf8(short).unwrap();
    let lines: Vec<&str> = short.lines().collect();
    assert_eq!(lines.len(), 3, "{short}");
    for (index, line) in lines.iter().enumerate() {
        let tail = format!(": Comum {} | {}", index + 1, "x".repeat(160));
        assert!(line.ends_with(&tail), "{line}");
    }
    let detail = project
        .vostok()
        .args(["memory", "search", "all", "comum", "--detalhe"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let detail = String::from_utf8(detail).unwrap();
    assert_eq!(detail.matches("> Termos encontrados: 1 de 1").count(), 3);
}

#[test]
fn short_memory_search_detail_is_cut_at_the_limit() {
    let project = Project::new();
    knowledge(&project, 6, &"x".repeat(2000));
    let detail = project
        .vostok()
        .args(["memory", "search", "all", "comum", "--detalhe"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let detail = String::from_utf8(detail).unwrap();
    assert!(
        detail.chars().count() <= vostok::output_budget::OUTPUT_LIMIT,
        "{}",
        detail.chars().count()
    );
    assert!(
        detail.contains("A saída inteira está em vostok/.state/saidas/"),
        "{detail}"
    );
    let saved: Vec<String> = fs::read_dir(project.harness().join(".state/saidas"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        saved.iter().any(|name| name.starts_with("memory-search-")),
        "{saved:?}"
    );
    let short = project
        .vostok()
        .args(["memory", "search", "all", "comum"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let short = String::from_utf8(short).unwrap();
    assert_eq!(short.lines().count(), 6, "{short}");
    assert!(
        short
            .lines()
            .last()
            .unwrap()
            .starts_with("Entradas omitidas: 1. "),
        "{short}"
    );
}
