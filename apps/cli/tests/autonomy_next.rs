//! Testes do vostok spec autonomy next: o próximo portão da spec sob o aval (SPEC-087).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::Project;
use vostok::commands::loops::{Counters, Scope, LAST_GATE_KEY};
use vostok::harness::Harness;

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) -> PathBuf {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}-x.md"));
    fs::write(
        &file,
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
    file
}

fn grant(project: &Project, id: &str, ate: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", ate, "--motivo", "conduza",
        ])
        .assert()
        .success();
}

fn next(project: &Project, id: &str) -> (i32, String) {
    let output = project
        .vostok()
        .args(["spec", "autonomy", "next", id])
        .output()
        .unwrap();
    let mut text = String::from_utf8(output.stdout).unwrap();
    text.push_str(&String::from_utf8(output.stderr).unwrap());
    (output.status.code().unwrap_or(-1), text)
}

fn write_task(project: &Project, spec: &str, task: &str, status: &str, wave: u32, mudar: &[&str]) {
    let folder = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("estado.yml"),
        format!(
            "id: {task}\nspec: {spec}\ntitle: \"Tarefa\"\ndepends_on: []\ncloses_after: []\nstatus: {status}\nwave: {wave}\n"
        ),
    )
    .unwrap();
    let items: String = mudar
        .iter()
        .map(|path| format!("- `{path}` (alterar): motivo\n"))
        .collect();
    fs::write(folder.join("execucao.md"), format!("### Mudar\n\n{items}")).unwrap();
}

fn write_plan(project: &Project, spec: &str) {
    let folder = project.harness().join("work/plans");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{spec}.md")),
        format!("---\nspec: {spec}\n---\n"),
    )
    .unwrap();
}

fn git(project: &Project, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn git_init(project: &Project) {
    git(project, &["init", "-q"]);
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "base"]);
}

fn autonomy_config(project: &Project) -> PathBuf {
    project.harness().join("config/autonomy.yml")
}

fn snapshot(dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            snapshot(&path, files);
        } else {
            files.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
}

fn voltas(project: &Project, id: &str) -> String {
    fs::read_to_string(
        project
            .harness()
            .join("work/voltas")
            .join(format!("{id}.md")),
    )
    .unwrap_or_default()
}

fn counters_file(project: &Project, id: &str) -> PathBuf {
    project
        .harness()
        .join(".state/loops")
        .join(format!("{id}.json"))
}

fn data_rows(table: &str) -> Vec<&str> {
    table
        .lines()
        .filter(|line| {
            line.strip_prefix("| ")
                .and_then(|rest| rest.chars().next())
                .is_some_and(|first| first.is_ascii_digit())
        })
        .collect()
}

fn assert_gate(project: &Project, id: &str, expected: &str) {
    let (code, out) = next(project, id);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("Próximo: {expected}\n")), "{out}");
    assert!(out.contains("Motivo: "), "{out}");
}

fn assert_stop(project: &Project, id: &str, expected: &str) {
    let (code, out) = next(project, id);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("Parar: {expected}")), "{out}");
    assert!(!out.contains("Erro:"), "{out}");
}

#[test]
fn autonomy_next_follows_the_spec_gates() {
    let cases = [
        ("draft", "draft", false, "refine-spec SPEC-001"),
        ("refined", "refined", false, "approve-spec SPEC-001"),
        ("refined", "approved", false, "plan-tasks SPEC-001"),
        ("refined", "approved", true, "approve-plan SPEC-001"),
    ];
    for (dir, status, plan, expected) in cases {
        let project = Project::new();
        write_spec(&project, dir, "SPEC-001", status);
        if plan {
            write_plan(&project, "SPEC-001");
        }
        grant(&project, "SPEC-001", "implemented");
        assert_gate(&project, "SPEC-001", expected);
    }
}

#[test]
fn autonomy_next_follows_the_task_waves() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");

    write_task(&project, "SPEC-001", "TASK-01", "pending", 1, &["src/a.rs"]);
    write_task(&project, "SPEC-001", "TASK-02", "pending", 1, &["src/b.rs"]);
    assert_gate(
        &project,
        "SPEC-001",
        "approve-task SPEC-001 TASK-01 TASK-02",
    );

    write_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "approved",
        1,
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        1,
        &["src/b.rs"],
    );
    assert_gate(&project, "SPEC-001", "execute-task SPEC-001 onda 1");

    write_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "executed",
        1,
        &["src/a.rs"],
    );
    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");

    let src = project.root().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.rs"), "base\n").unwrap();
    git_init(&project);
    write_task(&project, "SPEC-001", "TASK-01", "done", 1, &["src/a.rs"]);
    write_task(&project, "SPEC-001", "TASK-02", "done", 1, &["src/b.rs"]);
    write_task(&project, "SPEC-001", "TASK-03", "pending", 2, &["src/c.rs"]);
    fs::write(src.join("a.rs"), "mudou\n").unwrap();
    assert_gate(&project, "SPEC-001", "approve-commit SPEC-001 onda 1");

    git(&project, &["add", "src/a.rs"]);
    git(&project, &["commit", "-qm", "onda 1"]);
    assert_gate(&project, "SPEC-001", "approve-task SPEC-001 TASK-03");
}

#[test]
fn autonomy_next_only_reads() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_plan(&project, "SPEC-001");
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "done", 1, &["src/a.rs"]);
    write_task(&project, "SPEC-001", "TASK-02", "pending", 2, &["src/b.rs"]);

    let work = project.harness().join("work");
    let mut before = BTreeMap::new();
    snapshot(&work, &mut before);
    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    let mut after = BTreeMap::new();
    snapshot(&work, &mut after);
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    assert!(before == after, "o next alterou arquivos de work/");
}

#[test]
fn autonomy_next_stops_with_the_reason() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "blocked", 1, &[]);
    assert_stop(&project, "SPEC-001", "a SPEC-001 não está sob o aval");

    grant(&project, "SPEC-001", "implemented");
    assert_stop(&project, "SPEC-001", "a TASK-01 está bloqueada");

    write_task(&project, "SPEC-001", "TASK-01", "awaiting_review", 1, &[]);
    assert_stop(
        &project,
        "SPEC-001",
        "aguardando conferência do usuário: TASK-01",
    );

    write_task(&project, "SPEC-001", "TASK-01", "in_progress", 1, &[]);
    assert_stop(&project, "SPEC-001", "a TASK-01 está em in_progress");
}

#[test]
fn autonomy_next_resumes_the_finish_of_a_validating_task() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "validating", 1, &[]);
    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");

    write_task(&project, "SPEC-001", "TASK-02", "pending", 1, &[]);
    let state = project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01/estado.yml");
    let text = fs::read_to_string(&state)
        .unwrap()
        .replace("closes_after: []", "closes_after: [TASK-02]");
    fs::write(&state, text).unwrap();
    assert_gate(&project, "SPEC-001", "approve-task SPEC-001 TASK-02");
}

#[test]
fn autonomy_next_at_the_ate_stops() {
    let project = Project::new();
    let spec = write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    let text = fs::read_to_string(&spec)
        .unwrap()
        .replace("status: planned", "status: implemented");
    fs::write(&spec, text).unwrap();

    assert_stop(
        &project,
        "SPEC-001",
        "a SPEC-001 chegou ao ate (implemented)",
    );
}

#[test]
fn autonomy_next_of_another_spec_cites_the_owner() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "refined");
    write_spec(&project, "refined", "SPEC-002", "refined");
    grant(&project, "SPEC-001", "implemented");

    assert_stop(
        &project,
        "SPEC-002",
        "a SPEC-002 não está sob o aval; o aval ativo é da SPEC-001 e vale só para ela.",
    );
}

#[test]
fn autonomy_next_with_awaiting_review_by_the_coordinator_finishes() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    let config = fs::read_to_string(autonomy_config(&project))
        .unwrap()
        .replace("evidence_review: usuario", "evidence_review: coordenador");
    assert!(config.contains("evidence_review: coordenador"), "{config}");
    fs::write(autonomy_config(&project), config).unwrap();
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "awaiting_review", 1, &[]);

    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");
}

fn shared_project() -> Project {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    let src = project.root().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.rs"), "base\n").unwrap();
    fs::write(src.join("b.rs"), "base\n").unwrap();
    git_init(&project);
    project
}

#[test]
fn autonomy_next_shared_file_goes_to_the_started_later_wave() {
    let project = shared_project();
    write_task(&project, "SPEC-001", "TASK-01", "done", 1, &["src/a.rs"]);
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "executed",
        2,
        &["src/a.rs"],
    );
    fs::write(project.root().join("src/a.rs"), "onda 2\n").unwrap();

    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-02");
}

#[test]
fn autonomy_next_shared_file_stays_before_the_later_wave_starts() {
    let project = shared_project();
    write_task(&project, "SPEC-001", "TASK-01", "done", 1, &["src/a.rs"]);
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/a.rs"],
    );
    fs::write(project.root().join("src/a.rs"), "onda 1\n").unwrap();

    assert_gate(&project, "SPEC-001", "approve-commit SPEC-001 onda 1");
}

#[test]
fn autonomy_next_shared_file_leaves_the_earlier_reason() {
    let project = shared_project();
    write_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "done",
        1,
        &["src/a.rs", "src/b.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "executed",
        2,
        &["src/a.rs"],
    );
    fs::write(project.root().join("src/a.rs"), "mudou\n").unwrap();
    fs::write(project.root().join("src/b.rs"), "mudou\n").unwrap();

    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Próximo: approve-commit SPEC-001 onda 1\n"),
        "{out}"
    );
    assert!(out.contains("src/b.rs"), "{out}");
    assert!(!out.contains("src/a.rs"), "{out}");
}

#[test]
fn autonomy_next_shared_file_with_both_waves_done() {
    let project = shared_project();
    write_task(&project, "SPEC-001", "TASK-01", "done", 1, &["src/a.rs"]);
    write_task(&project, "SPEC-001", "TASK-02", "done", 2, &["src/a.rs"]);
    fs::write(project.root().join("src/a.rs"), "mudou\n").unwrap();

    assert_gate(&project, "SPEC-001", "approve-commit SPEC-001 onda 2");
}

fn write_waiting_task(
    project: &Project,
    spec: &str,
    task: &str,
    wave: u32,
    closes_after: &[&str],
    mudar: &[&str],
) {
    write_task(project, spec, task, "executed", wave, mudar);
    let estado = project
        .harness()
        .join("work/tasks")
        .join(spec)
        .join(task)
        .join("estado.yml");
    let text = fs::read_to_string(&estado).unwrap().replace(
        "closes_after: []",
        &format!("closes_after: [{}]", closes_after.join(", ")),
    );
    fs::write(&estado, text).unwrap();
}

fn write_validating_waiting_task(
    project: &Project,
    spec: &str,
    task: &str,
    wave: u32,
    closes_after: &[&str],
    mudar: &[&str],
) {
    write_waiting_task(project, spec, task, wave, closes_after, mudar);
    let estado = project
        .harness()
        .join("work/tasks")
        .join(spec)
        .join(task)
        .join("estado.yml");
    let text = fs::read_to_string(&estado)
        .unwrap()
        .replace("status: executed", "status: validating");
    fs::write(&estado, text).unwrap();
}

fn reason_of(project: &Project, id: &str) -> String {
    let (code, out) = next(project, id);
    assert_eq!(code, 0, "{out}");
    out.lines()
        .find_map(|line| line.strip_prefix("Motivo: "))
        .unwrap_or_else(|| panic!("sem motivo: {out}"))
        .to_string()
}

#[test]
fn autonomy_next_waiting_commits_the_wave() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );
    fs::write(project.root().join("src/a.rs"), "onda 1\n").unwrap();

    assert_gate(&project, "SPEC-001", "approve-commit SPEC-001 onda 1");
}

#[test]
fn autonomy_next_waiting_goes_to_the_next_wave() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );

    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Próximo: execute-task SPEC-001 onda 2\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "Motivo: a onda 2 tem tarefas aprovadas para executar; \
             a TASK-01 espera fechamento por TASK-02, que está na onda 2"
        ),
        "{out}"
    );
}

#[test]
fn autonomy_next_waiting_names_every_wave() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02", "TASK-03"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-03", "pending", 3, &[]);

    let reason = reason_of(&project, "SPEC-001");
    assert!(
        reason.ends_with(
            "a TASK-01 espera fechamento por TASK-02 e TASK-03, que estão nas ondas 2 e 3"
        ),
        "{reason}"
    );
}

#[test]
fn autonomy_next_waiting_returns_to_finish() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-02", "done", 2, &["src/b.rs"]);
    write_task(&project, "SPEC-001", "TASK-03", "approved", 3, &[]);

    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");
}

#[test]
fn autonomy_next_waiting_for_a_missing_task_stops() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-09"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );

    assert_stop(
        &project,
        "SPEC-001",
        "a TASK-01 espera fechamento por TASK-09, que não existe na SPEC-001",
    );
}

#[test]
fn autonomy_next_waiting_without_work_stops() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "in_progress",
        2,
        &["src/b.rs"],
    );

    assert_stop(
        &project,
        "SPEC-001",
        "a TASK-01 espera fechamento por TASK-02, e nenhuma onda seguinte tem o que fazer",
    );
    let (_, out) = next(&project, "SPEC-001");
    assert!(!out.contains("finish-task"), "{out}");
}

#[test]
fn autonomy_next_waiting_names_only_the_pending() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02", "TASK-03"],
        &["src/a.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-02", "done", 2, &["src/b.rs"]);
    write_task(&project, "SPEC-001", "TASK-03", "approved", 3, &[]);

    let reason = reason_of(&project, "SPEC-001");
    assert!(
        reason.ends_with("a TASK-01 espera fechamento por TASK-03, que está na onda 3"),
        "{reason}"
    );
    assert!(!reason.contains("TASK-02"), "{reason}");
}

#[test]
fn autonomy_next_waiting_with_approved_in_the_wave_executes() {
    let project = shared_project();
    write_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-03"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        1,
        &["src/b.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-03", "pending", 2, &[]);

    assert_gate(&project, "SPEC-001", "execute-task SPEC-001 onda 1");
}

#[test]
fn autonomy_next_validating_waiting_commits_the_wave() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );
    fs::write(project.root().join("src/a.rs"), "onda 1\n").unwrap();

    assert_gate(&project, "SPEC-001", "approve-commit SPEC-001 onda 1");
}

#[test]
fn autonomy_next_validating_waiting_goes_to_the_next_wave() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );

    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Próximo: execute-task SPEC-001 onda 2\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "Motivo: a onda 2 tem tarefas aprovadas para executar; \
             a TASK-01 espera fechamento por TASK-02, que está na onda 2"
        ),
        "{out}"
    );
}

#[test]
fn autonomy_next_validating_waiting_returns_to_finish() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-02", "done", 2, &["src/b.rs"]);
    write_task(&project, "SPEC-001", "TASK-03", "approved", 3, &[]);

    assert_gate(&project, "SPEC-001", "finish-task SPEC-001 TASK-01");
}

#[test]
fn autonomy_next_validating_waiting_for_a_missing_task_stops() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-09"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "approved",
        2,
        &["src/b.rs"],
    );

    assert_stop(
        &project,
        "SPEC-001",
        "a TASK-01 espera fechamento por TASK-09, que não existe na SPEC-001",
    );
}

#[test]
fn autonomy_next_validating_waiting_without_work_stops() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(
        &project,
        "SPEC-001",
        "TASK-02",
        "in_progress",
        2,
        &["src/b.rs"],
    );

    assert_stop(
        &project,
        "SPEC-001",
        "a TASK-01 espera fechamento por TASK-02, e nenhuma onda seguinte tem o que fazer",
    );
    let (_, out) = next(&project, "SPEC-001");
    assert!(!out.contains("finish-task"), "{out}");
}

#[test]
fn autonomy_next_validating_waiting_with_pending_in_the_wave_approves() {
    let project = shared_project();
    write_validating_waiting_task(
        &project,
        "SPEC-001",
        "TASK-01",
        1,
        &["TASK-02"],
        &["src/a.rs"],
    );
    write_task(&project, "SPEC-001", "TASK-02", "pending", 1, &["src/b.rs"]);

    assert_gate(&project, "SPEC-001", "approve-task SPEC-001 TASK-02");
}

#[test]
fn autonomy_next_skill_names_validating_waiting() {
    let skill = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/harness/skills/default/conduct-spec/SKILL.md"
    ))
    .unwrap();
    assert!(
        skill.contains("Tarefa `executed` ou `validating` à espera de fechamento"),
        "{skill}"
    );
}

#[test]
fn conduct_loops_repeated_gate_counts_three_of_two() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    grant(&project, "SPEC-001", "approved");
    for _ in 0..2 {
        let (_, out) = next(&project, "SPEC-001");
        assert!(!out.contains("## Voltas detectadas"), "{out}");
    }
    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Próximo: refine-spec SPEC-001\n"), "{out}");
    assert!(out.contains("## Voltas detectadas"), "{out}");
    assert!(
        out.contains("- portao-repetido em portão refine-spec SPEC-001: 3 de 2"),
        "{out}"
    );
    let table = voltas(&project, "SPEC-001");
    let rows = data_rows(&table);
    assert_eq!(rows.len(), 1, "{table}");
    assert!(
        rows[0].contains("| portao-repetido | portão refine-spec SPEC-001 |"),
        "{table}"
    );
    assert!(rows[0].contains("| 3 | 2 | não |"), "{table}");
}

#[test]
fn conduct_loops_changed_artifacts_reset_the_streak() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "pending", 1, &["src/a.rs"]);
    let mut outputs = Vec::new();
    for _ in 0..2 {
        outputs.push(next(&project, "SPEC-001").1);
    }
    write_task(&project, "SPEC-001", "TASK-01", "pending", 1, &["src/b.rs"]);
    for _ in 0..2 {
        outputs.push(next(&project, "SPEC-001").1);
    }
    for out in &outputs {
        assert!(
            out.contains("Próximo: approve-task SPEC-001 TASK-01\n"),
            "{out}"
        );
        assert!(!out.contains("## Voltas detectadas"), "{out}");
    }
    assert!(!project.harness().join("work/voltas/SPEC-001.md").exists());
}

#[test]
fn conduct_loops_alternation_targets_the_task() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented");
    let mut outputs = Vec::new();
    for _ in 0..3 {
        write_task(&project, "SPEC-001", "TASK-01", "pending", 1, &["src/a.rs"]);
        let (_, out) = next(&project, "SPEC-001");
        assert!(
            out.contains("Próximo: approve-task SPEC-001 TASK-01\n"),
            "{out}"
        );
        outputs.push(out);
        write_task(
            &project,
            "SPEC-001",
            "TASK-01",
            "approved",
            1,
            &["src/a.rs"],
        );
        let (_, out) = next(&project, "SPEC-001");
        assert!(
            out.contains("Próximo: execute-task SPEC-001 onda 1\n"),
            "{out}"
        );
        outputs.push(out);
    }
    write_task(&project, "SPEC-001", "TASK-01", "pending", 1, &["src/a.rs"]);
    let (_, last) = next(&project, "SPEC-001");
    for out in &outputs {
        assert!(!out.contains("## Voltas detectadas"), "{out}");
    }
    assert!(last.contains("- alternancia em TASK-01: 3 de 2"), "{last}");
    assert!(
        last.contains("Proposta: dividir TASK-01 pela skill adjust-plan."),
        "{last}"
    );
    let table = voltas(&project, "SPEC-001");
    assert!(table.contains("| alternancia | TASK-01 |"), "{table}");
    assert!(!table.contains("portao-repetido"), "{table}");
}

#[test]
fn conduct_loops_brake_under_aval_returns_stop_and_ask() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    grant(&project, "SPEC-001", "approved");
    let mut last = (0, String::new());
    for _ in 0..6 {
        last = next(&project, "SPEC-001");
    }
    let (code, out) = last;
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Próximo: parar-e-perguntar SPEC-001\n"),
        "{out}"
    );
    assert!(
        out.contains("Motivo: freio de emergência: portao-repetido em portão refine-spec SPEC-001 chegou a 6 de 2 (freio em 6); o portão seria refine-spec SPEC-001"),
        "{out}"
    );
    assert!(out.contains("## Voltas detectadas"), "{out}");
    assert!(!out.contains("Freio:"), "{out}");
    let table = voltas(&project, "SPEC-001");
    let rows: Vec<&str> = data_rows(&table)
        .into_iter()
        .filter(|row| row.contains("| portao-repetido |"))
        .collect();
    assert_eq!(rows.len(), 4, "{table}");
    assert!(rows[3].ends_with("| 6 | 2 | sim |"), "{table}");

    let (code, out) = next(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Próximo: parar-e-perguntar SPEC-001\n"),
        "{out}"
    );
    let table = voltas(&project, "SPEC-001");
    assert_eq!(data_rows(&table).len(), 4, "{table}");
}

#[test]
fn conduct_loops_record_the_last_gate() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    grant(&project, "SPEC-001", "approved");
    next(&project, "SPEC-001");
    let harness = Harness::locate(project.root()).unwrap();
    let counters = Counters::open(&harness, &Scope::Spec("SPEC-001".into()));
    assert_eq!(
        counters.text(LAST_GATE_KEY),
        Some("refine-spec SPEC-001".to_string())
    );
}

#[test]
fn conduct_loops_without_aval_count_nothing() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    for _ in 0..3 {
        let (code, out) = next(&project, "SPEC-001");
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("Parar:"), "{out}");
    }
    assert!(!counters_file(&project, "SPEC-001").exists());
    assert!(!project.harness().join("work/voltas/SPEC-001.md").exists());
}
