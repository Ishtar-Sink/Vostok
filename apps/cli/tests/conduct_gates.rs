//! Testes do escopo do aval de tarefa nos portões, no `decision log --item` e no commit (SPEC-103).

mod aval;
mod common;

use std::fs;
use std::process::Command as Process;

use aval::{conduct_grant, git_init, write_spec, write_task};
use common::{failure_stderr, Project};

fn scene() -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);
    write_task(&project, "SPEC-001", "TASK-02", "pending", true);
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    project
}

const EMPTY_REGISTRO: &str =
    "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n";

fn complete_task_files(project: &Project, task: &str) {
    let folder = project.harness().join("work/tasks/SPEC-001").join(task);
    for name in [
        "verificacao.md",
        "criterios.md",
        "executivo.md",
        "tecnico.md",
    ] {
        fs::write(folder.join(name), "x\n").unwrap();
    }
    fs::write(folder.join("registro.md"), EMPTY_REGISTRO).unwrap();
}

fn registro(project: &Project, task: &str) -> String {
    let path = project
        .harness()
        .join("work/tasks/SPEC-001")
        .join(task)
        .join("registro.md");
    fs::read_to_string(path).unwrap_or_default()
}

fn stderr_of(project: &Project, args: &[&str]) -> String {
    failure_stderr(project.vostok().args(args))
}

fn any_stderr(project: &Project, args: &[&str]) -> String {
    let output = project.vostok().args(args).output().unwrap();
    String::from_utf8(output.stderr).unwrap()
}

const DECISION: [&str; 9] = [
    "decision",
    "log",
    "SPEC-001",
    "texto",
    "--checks",
    "C1,C2,C3,C4,C5,C6",
    "--etapa",
    "execute-task",
    "--fonte",
];

fn decision_args(item: &str) -> Vec<&str> {
    let mut args = DECISION.to_vec();
    args.extend(["SPEC-001", "--item", item]);
    args
}

fn decisions_file(project: &Project) -> std::path::PathBuf {
    project.harness().join("work/decisoes/SPEC-001.md")
}

#[test]
fn gate_refuses_item_outside_task_aval() {
    let project = scene();
    let before = registro(&project, "TASK-02");

    let err = stderr_of(
        &project,
        &["task", "approve", "approve", "SPEC-001", "TASK-02"],
    );

    assert!(
        err.contains("TASK-02 está fora do aval ativo da TASK-01"),
        "{err}"
    );
    assert!(err.contains("--pedido"), "{err}");
    assert_eq!(registro(&project, "TASK-02"), before);
}

#[test]
fn gate_with_pedido_records_the_words_in_the_item_registro() {
    let project = scene();
    complete_task_files(&project, "TASK-02");
    let args = [
        "task",
        "approve",
        "approve",
        "SPEC-001",
        "TASK-02",
        "--pedido",
        "aprove a segunda",
    ];

    let err = any_stderr(&project, &args);

    assert!(!err.contains("fora do aval"), "{err}");
    let text = registro(&project, "TASK-02");
    let line = text
        .lines()
        .find(|line| line.contains("pedido"))
        .unwrap_or("");
    assert!(line.contains("liberado"), "{text}");
    assert!(
        line.contains("task approve approve: aprove a segunda"),
        "{text}"
    );
}

#[test]
fn gate_refuses_start_and_finish_outside_task_aval() {
    let project = scene();

    for command in ["start", "finish"] {
        let err = stderr_of(&project, &["task", command, "SPEC-001", "TASK-02"]);
        assert!(
            err.contains("TASK-02 está fora do aval ativo da TASK-01"),
            "{err}"
        );
    }
}

#[test]
fn gate_all_flag_is_checked_against_every_task_of_the_spec() {
    let project = scene();

    let err = stderr_of(
        &project,
        &["task", "approve", "approve", "SPEC-001", "--all"],
    );

    assert!(err.contains("TASK-02"), "{err}");
    assert!(err.contains("fora do aval"), "{err}");
}

#[test]
fn gate_on_the_task_under_aval_is_not_refused_by_the_gate() {
    let project = scene();

    let err = any_stderr(&project, &["task", "start", "SPEC-001", "TASK-01"]);

    assert!(!err.contains("fora do aval"), "{err}");
}

#[test]
fn gate_without_task_aval_is_not_checked() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-02", "pending", true);

    let err = any_stderr(&project, &["task", "start", "SPEC-001", "TASK-02"]);

    assert!(!err.contains("fora do aval"), "{err}");
}

const WITHOUT_IDS: [&[&str]; 5] = [
    &["task", "start", "SPEC-001"],
    &["task", "start"],
    &["task", "begin"],
    &["task", "finish"],
    &["task", "approve", "approve"],
];

#[test]
fn gate_without_ids_under_task_aval_is_checked() {
    let project = scene();

    for args in WITHOUT_IDS {
        let err = stderr_of(&project, args);
        assert!(
            err.contains("sob o aval de SPEC-001/TASK-01"),
            "{args:?}: {err}"
        );
        assert!(err.contains("informe a spec e a tarefa"), "{args:?}: {err}");
    }
}

#[test]
fn gate_without_ids_and_without_aval_keeps_the_own_usage_refusal() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "pending", true);

    for args in WITHOUT_IDS {
        let err = any_stderr(&project, args);
        assert!(!err.contains("sob o aval de"), "{args:?}: {err}");
    }
}

#[test]
fn gate_with_empty_pedido_is_refused() {
    let project = scene();
    let args = ["task", "start", "SPEC-001", "TASK-02", "--pedido", "  "];

    let err = stderr_of(&project, &args);

    assert!(err.contains("--pedido vazio"), "{err}");
}

#[test]
fn pedido_outside_a_gate_is_refused() {
    let project = scene();

    let err = stderr_of(&project, &["task", "status", "SPEC-001", "--pedido", "x"]);

    assert!(err.contains("--pedido só vale em"), "{err}");
}

#[test]
fn decision_log_item_outside_task_aval_is_refused() {
    let project = scene();

    let err = stderr_of(&project, &decision_args("TASK-02"));

    assert!(
        err.contains("TASK-02 está fora do escopo do aval ativo"),
        "{err}"
    );
    assert!(!decisions_file(&project).exists());
}

#[test]
fn decision_log_item_under_task_aval_is_registered() {
    let project = scene();

    let out = project
        .vostok()
        .args(decision_args("TASK-01"))
        .output()
        .unwrap();

    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("Decisão 1 registrada"), "{stdout}");
    let text = fs::read_to_string(decisions_file(&project)).unwrap();
    assert!(text.contains("| TASK-01: texto |"), "{text}");
}

#[test]
fn decision_log_item_unknown_is_refused() {
    let project = scene();

    let err = stderr_of(&project, &decision_args("TASK-99"));

    assert!(err.contains("não foi encontrada"), "{err}");
    assert!(!decisions_file(&project).exists());
}

fn commit_scene() -> Project {
    let project = scene();
    git_init(&project);
    fs::create_dir_all(project.root().join("src")).unwrap();
    fs::write(project.root().join("src/a.rs"), "a\n").unwrap();
    fs::write(project.root().join("src/b.rs"), "b\n").unwrap();
    project
        .vostok()
        .args(["commit", "check"])
        .assert()
        .success();
    project
}

fn head(project: &Project) -> String {
    let out = Process::new("git")
        .arg("-C")
        .arg(project.root())
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

fn commit_with(project: &Project, args: &[&str]) -> std::process::Output {
    project
        .vostok()
        .arg("commit")
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .write_stdin("feat: a\n")
        .output()
        .unwrap()
}

#[test]
fn commit_refuses_file_outside_mudar_listing_it() {
    let project = commit_scene();
    let before = head(&project);

    let out = commit_with(&project, &["commit", "src/a.rs", "src/b.rs"]);

    let err = String::from_utf8(out.stderr).unwrap();
    assert!(!out.status.success(), "{err}");
    assert!(
        err.contains("src/b.rs") && err.contains("fora de \"Mudar\""),
        "{err}"
    );
    let listed = err.split("fora de \"Mudar\"").nth(1).unwrap_or("");
    assert!(!listed.contains("src/a.rs"), "{err}");
    assert_eq!(head(&project), before);
}

#[test]
fn commit_without_paths_under_task_aval_is_refused() {
    let project = commit_scene();

    let out = commit_with(&project, &["commit"]);

    let err = String::from_utf8(out.stderr).unwrap();
    assert!(!out.status.success(), "{err}");
    assert!(err.contains("informe os caminhos de \"Mudar\""), "{err}");
}

#[test]
fn commit_with_only_mudar_files_is_not_refused_by_the_gate() {
    let project = commit_scene();

    let out = commit_with(&project, &["commit", "src/a.rs"]);

    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("Commit feito e liberado"), "{stdout}");
}

#[test]
fn commit_without_task_aval_is_not_restricted() {
    let project = Project::new();
    git_init(&project);
    fs::create_dir_all(project.root().join("src")).unwrap();
    fs::write(project.root().join("src/a.rs"), "a\n").unwrap();
    fs::write(project.root().join("src/b.rs"), "b\n").unwrap();
    project
        .vostok()
        .args(["commit", "check"])
        .assert()
        .success();

    let out = commit_with(&project, &["commit", "src/a.rs", "src/b.rs"]);

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
