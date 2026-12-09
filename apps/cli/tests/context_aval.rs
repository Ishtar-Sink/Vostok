//! O bloco "Sob o aval" do `vostok context load`: só com aval ativo, uma linha por aval (SPEC-103, TASK-05).

mod common;

use std::fs;

use common::Project;
use vostok::commands::autonomy::record::{Record, Target};
use vostok::commands::autonomy::rule;
use vostok::harness::Harness;

const TITLE: &str = "# Sob o aval";

fn run_load(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["context", "load"])
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn load(project: &Project, skill: Option<&str>) -> String {
    let args: Vec<&str> = skill.map_or(Vec::new(), |name| vec!["--skill", name]);
    let first = run_load(project, &args);
    let total = first
        .lines()
        .next()
        .and_then(|line| line.split(" (parte 1 de ").nth(1))
        .and_then(|rest| rest.trim_end_matches(')').parse::<usize>().ok())
        .unwrap_or(1);
    let mut out = first;
    for part in 2..=total {
        let number = part.to_string();
        let mut with_part = args.clone();
        with_part.extend(["--parte", number.as_str()]);
        out.push_str(&run_load(project, &with_part));
    }
    out
}

fn write_spec(project: &Project, id: &str) {
    let folder = project.harness().join("work/specs/refined");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{id}-x.md")),
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: planned\n---\n\n# X\n"),
    )
    .unwrap();
}

fn grant_spec(project: &Project, id: &str) {
    project
        .vostok()
        .args([
            "spec",
            "autonomy",
            "grant",
            id,
            "--ate",
            "implemented",
            "--motivo",
            "vai",
        ])
        .assert()
        .success();
}

fn record(target: Target, project: &Project) -> Record {
    Record {
        target,
        desde: "approved".into(),
        ate: "done".into(),
        pai: None,
        plano: "p1".into(),
        regra: rule::hash(&Harness::locate(project.root()).unwrap()),
        motivo: "vai".into(),
        data: "2026-12-09T12:00:00Z".into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn block(record: &Record) -> String {
    record.block_lines().join("\n") + "\n"
}

fn write_task(project: &Project, extra: &str) {
    let folder = project.harness().join("work/tasks/SPEC-001/TASK-01");
    fs::create_dir_all(&folder).unwrap();
    let head = "id: TASK-01\nspec: SPEC-001\nstatus: approved\n";
    fs::write(folder.join("estado.yml"), format!("{head}{extra}")).unwrap();
}

fn write_project(project: &Project, extra: &str) {
    let folder = project.harness().join("work/projects/PRJ-001");
    fs::create_dir_all(&folder).unwrap();
    let head = "id: PRJ-001\ntitle: P\nstatus: clear\n";
    fs::write(folder.join("estado.yml"), format!("{head}{extra}")).unwrap();
}

fn task_target() -> Target {
    Target::Task {
        spec: "SPEC-001".into(),
        task: "TASK-01".into(),
    }
}

fn granted_task(project: &Project) {
    let aval = record(task_target(), project);
    write_task(project, &block(&aval));
}

fn granted_project(project: &Project) {
    let mut aval = record(Target::Project("PRJ-001".into()), project);
    aval.regra = String::new();
    write_project(project, &block(&aval));
}

fn lines_starting<'a>(out: &'a str, prefix: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|line| line.starts_with(prefix))
        .collect()
}

#[test]
fn context_aval_without_aval_prints_no_block() {
    let project = Project::new();
    granted_task(&project);
    assert!(load(&project, None).contains(TITLE));

    write_task(&project, "");
    write_spec(&project, "SPEC-001");
    assert!(!load(&project, None).contains(TITLE));
    assert!(!load(&project, Some("approve-task")).contains(TITLE));
}

#[test]
fn context_aval_task_aval_prints_one_block_with_level_and_id() {
    let project = Project::new();
    granted_task(&project);
    let out = load(&project, None);
    assert_eq!(out.matches(TITLE).count(), 1, "{out}");
    let lines = lines_starting(
        &out,
        "- SPEC-001/TASK-01: nível tarefa, desde approved, até done, dado em 2026-12-09T12:00:00Z.",
    );
    assert_eq!(lines.len(), 1, "{out}");
    assert!(
        lines[0].contains("vostok conduct status SPEC-001/TASK-01"),
        "{}",
        lines[0]
    );
}

#[test]
fn context_aval_spec_aval_prints_the_line_and_the_status_command() {
    let project = Project::new();
    write_spec(&project, "SPEC-001");
    grant_spec(&project, "SPEC-001");
    let out = load(&project, None);
    let lines = lines_starting(&out, "- SPEC-001: nível spec,");
    assert_eq!(lines.len(), 1, "{out}");
    for part in [
        "até implemented",
        "Decisões registradas: 0",
        "vale só para a SPEC-001",
        "vostok spec autonomy status SPEC-001",
    ] {
        assert!(lines[0].contains(part), "{part}: {}", lines[0]);
    }
}

#[test]
fn context_aval_project_aval_prints_the_line() {
    let project = Project::new();
    granted_project(&project);
    let out = load(&project, None);
    let lines = lines_starting(&out, "- PRJ-001: nível projeto,");
    assert_eq!(lines.len(), 1, "{out}");
    assert!(
        lines[0].contains("vostok spec autonomy status <SPEC_ID>"),
        "{}",
        lines[0]
    );
}

#[test]
fn context_aval_revoked_task_aval_prints_no_block() {
    let project = Project::new();
    granted_project(&project);
    let mut revoked = record(task_target(), &project);
    revoked.revogado = Some("2026-12-09T13:00:00Z".into());
    revoked.revogado_motivo = Some("pare".into());
    write_task(&project, &block(&revoked));
    let out = load(&project, None);
    assert!(out.contains(TITLE), "{out}");
    assert_eq!(lines_starting(&out, "- PRJ-001:").len(), 1, "{out}");
    assert!(
        lines_starting(&out, "- SPEC-001/TASK-01").is_empty(),
        "{out}"
    );
}

#[test]
fn context_aval_changed_rule_drops_the_task_aval() {
    let project = Project::new();
    granted_project(&project);
    granted_task(&project);
    let config = project.harness().join("config/autonomy.yml");
    let text = fs::read_to_string(&config).unwrap();
    let changed = text.replace("evidence_review: usuario", "evidence_review: coordenador");
    assert!(
        changed.contains("evidence_review: coordenador"),
        "{changed}"
    );
    fs::write(&config, changed).unwrap();
    let out = load(&project, None);
    assert!(out.contains(TITLE), "{out}");
    assert_eq!(lines_starting(&out, "- PRJ-001:").len(), 1, "{out}");
    assert!(
        lines_starting(&out, "- SPEC-001/TASK-01").is_empty(),
        "{out}"
    );
}

#[test]
fn context_aval_skill_fills_the_etapa() {
    let project = Project::new();
    granted_task(&project);
    let with_skill = load(&project, Some("approve-task"));
    assert!(
        with_skill.contains("--etapa approve-task --fonte"),
        "{with_skill}"
    );
    assert!(!with_skill.contains("--etapa <skill>"), "{with_skill}");
    assert!(load(&project, None).contains("--etapa <skill> --fonte"));
}

#[test]
fn context_aval_illegible_task_aval_is_cited_without_releasing() {
    let project = Project::new();
    write_task(
        &project,
        "autonomy:\n  ate: done\n  data: 2026-12-09T12:00:00Z\n",
    );
    let out = load(&project, None);
    let lines = lines_starting(&out, "- SPEC-001/TASK-01: nível tarefa, aval ilegível");
    assert_eq!(lines.len(), 1, "{out}");
    assert!(lines[0].contains("Não libera nada"), "{}", lines[0]);
}
