//! Relatório da condução da spec arquivada (SPEC-129, RF-05).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{passes, read, run, write_task};
use common::Project;

const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const OPEN: &str = "vostok/work/decisoes/SPEC-001.md";
const ARCHIVED: &str = "vostok/work/.archive/SPEC-001/decisoes.md";
const NONE: &str = "Nenhuma decisão registrada no aval.";
const ROW: &str = "| 1 | refine-spec | Seguir o plano | RF-05 |";
const REPORT: [&str; 3] = ["decision", "report", "SPEC-001"];
const LOG: [&str; 10] = [
    "decision",
    "log",
    "SPEC-001",
    "Seguir o plano",
    "--checks",
    "C1,C2,C3,C4,C5,C6",
    "--etapa",
    "refine-spec",
    "--fonte",
    "RF-05",
];
const GRANT: [&str; 8] = [
    "spec",
    "autonomy",
    "grant",
    "SPEC-001",
    "--ate",
    "implemented",
    "--motivo",
    "conduz",
];

fn granted() -> Project {
    let project = Project::new();
    let spec = "---\nid: SPEC-001\ntitle: Exemplo\nstatus: draft\n---\n\n# Exemplo\n";
    write_file(&project, SPEC, spec);
    passes(&project, &GRANT);
    project
}

fn archive(project: &Project) {
    let spec = read(project, SPEC).replace("status: draft", "status: implemented");
    write_file(project, SPEC, &spec);
    write_task(project, "SPEC-001/TASK-01", "TASK-01", "done", "RF-01");
    for step in ["create", "build", "archive"] {
        passes(project, &["finalize", step, "SPEC-001"]);
    }
}

#[test]
fn archived_report_lists_the_decisions() {
    let project = granted();
    passes(&project, &LOG);
    archive(&project);
    assert!(!project.root().join(OPEN).exists());
    assert!(project.root().join(ARCHIVED).is_file());
    let stdout = passes(&project, &REPORT);
    assert!(
        stdout.contains("| # | Etapa | Decisão | Fonte |"),
        "{stdout}"
    );
    assert!(stdout.contains(ROW), "{stdout}");
    assert!(!stdout.contains(NONE), "{stdout}");
}

#[test]
fn archived_report_without_decisions_says_none() {
    let project = granted();
    archive(&project);
    assert!(!project.root().join(ARCHIVED).exists());
    let stdout = passes(&project, &REPORT);
    assert!(stdout.contains(NONE), "{stdout}");
}

#[test]
fn open_report_keeps_reading_the_open_file() {
    let project = granted();
    assert!(passes(&project, &REPORT).contains(NONE));
    passes(&project, &LOG);
    let old = read(&project, OPEN).replace("Seguir o plano", "Decisão do arquivo antigo");
    write_file(&project, ARCHIVED, &old);
    let stdout = passes(&project, &REPORT);
    assert!(stdout.contains(ROW), "{stdout}");
    assert!(!stdout.contains("Decisão do arquivo antigo"), "{stdout}");
}

#[test]
fn unreadable_decisions_file_is_reported() {
    let project = granted();
    passes(&project, &LOG);
    archive(&project);
    let archived = project.root().join(ARCHIVED);
    std::fs::remove_file(&archived).unwrap();
    std::fs::create_dir(&archived).unwrap();
    let (code, stdout, stderr) = run(&project, &REPORT);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(stderr.contains("não foi possível ler"), "{stderr}");
    assert!(stderr.contains("decisoes.md"), "{stderr}");
    assert!(!stdout.contains(NONE), "{stdout}");
}
