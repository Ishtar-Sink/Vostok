//! As histórias no relatório de métricas e nos documentos da finalização (SPEC-115, RF-27, RF-28 e
//! CT-20).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{passes, read, run, set_light_limit};
use common::story_fixture::{
    accept_story, archive_spec, created_without_stories, decide, ready_story, remove_story,
    set_statuses, spec_status, story_file,
};
use common::Project;
use serde_json::{json, Value};

const REPORT: [&str; 3] = ["metrics", "report", "SPEC-001"];
const SOURCES: [&str; 3] = ["finalize", "sources", "SPEC-001"];
const STORY_1: &str = "  história STO-01 (Exportar): tarefas TASK-01, TASK-02 · tokens equivalentes 3000 · chamadas 30 · tempo ativo 120 s · recusas 1\n";
const STORY_2: &str = "  história STO-02 (Agendar): tarefas TASK-03, TASK-04 · tokens equivalentes sem dado · chamadas sem dado · tempo pelo registro 0 s · recusas 0\n";

fn write_metrics(project: &Project, task: &str, equivalent: u64, calls: u64) {
    let yaml = format!(
        "spec: SPEC-001\ntask: {task}\nsource: transcript\nversion: 1.0.0\nversions_seen: [1.0.0]\n\
         calls: {calls}\nturns: 2\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: 60\nwaits: 0\nwait_seconds: 0\n\
         max_context: 0\ntruncated_outputs: 0\n"
    );
    let path = format!("vostok/work/metrics/SPEC-001/{task}.yml");
    write_file(project, &path, &yaml);
}

#[track_caller]
fn accepted(project: &Project, id: &str) {
    let (code, stdout, stderr) = accept_story(project, id);
    assert_eq!(code, 0, "{stdout}{stderr}");
}

/// A STO-01 recusada uma vez, corrigida e aceita; a STO-02 por fazer.
fn decided_story() -> Project {
    let project = ready_story();
    let reject = [
        "story",
        "reject",
        "SPEC-001",
        "STO-01",
        "--reason",
        "falta o total",
        "--tasks",
        "TASK-02",
    ];
    passes(&project, &reject);
    set_statuses(&project, &["TASK-02"], "done");
    accepted(&project, "STO-01");
    project
}

fn measured_story() -> Project {
    let project = decided_story();
    write_metrics(&project, "TASK-01", 1000, 10);
    write_metrics(&project, "TASK-02", 2000, 20);
    project
}

/// Data gravada no último aceite da história.
fn accept_date(project: &Project, id: &str) -> String {
    let file = story_file(project, id);
    let accept = file.rfind("result: accepted").expect("a história aceita");
    let mut lines = file[accept..].lines();
    let at = lines.find_map(|line| line.trim().strip_prefix("at: "));
    at.expect("a data do aceite").to_string()
}

#[test]
fn rf27_report_sums_cost_time_and_refusals_per_story() {
    let project = measured_story();
    let stdout = passes(&project, &REPORT);
    assert!(stdout.contains(&format!("{STORY_1}{STORY_2}")), "{stdout}");
    let last_task = stdout.find("  TASK-04").expect("a linha da TASK-04");
    assert!(last_task < stdout.find(STORY_1).unwrap(), "{stdout}");
    let one_task = passes(&project, &["metrics", "report", "SPEC-001", "TASK-01"]);
    assert!(one_task.contains("  TASK-01 "), "{one_task}");
    assert!(!one_task.contains("história"), "{one_task}");
}

#[test]
fn rf27_report_json_carries_the_stories() {
    let project = measured_story();
    let stdout = passes(&project, &["metrics", "report", "SPEC-001", "--json"]);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    let expected = json!([
        { "id": "STO-01", "title": "Exportar", "tasks": ["TASK-01", "TASK-02"], "equivalent": 3000,
          "calls": 30, "active_seconds": 120, "record_seconds": 0, "rejections": 1 },
        { "id": "STO-02", "title": "Agendar", "tasks": ["TASK-03", "TASK-04"], "equivalent": null,
          "calls": null, "active_seconds": null, "record_seconds": 0, "rejections": 0 },
    ]);
    assert_eq!(report["specs"][0]["stories"], expected);
}

#[test]
fn rf27_archived_spec_keeps_the_stories() {
    let project = measured_story();
    archive_spec(&project);
    let stdout = passes(&project, &REPORT);
    assert!(stdout.contains(&format!("{STORY_1}{STORY_2}")), "{stdout}");
}

#[test]
fn rf27_voided_accept_is_not_a_refusal() {
    let project = measured_story();
    decide(&project, "STO-02", "voided");
    let stdout = passes(&project, &REPORT);
    assert!(stdout.contains(STORY_2), "{stdout}");
}

#[test]
fn rnf03_report_without_stories_has_no_stories_key() {
    let project = created_without_stories();
    write_metrics(&project, "TASK-01", 1000, 10);
    let stdout = passes(&project, &["metrics", "report", "SPEC-001", "--json"]);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["specs"][0]["id"], "SPEC-001");
    assert!(report["specs"][0].get("stories").is_none(), "{stdout}");
}

#[test]
fn cb18_missing_story_file_stops_the_report_and_the_sources() {
    let project = decided_story();
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    accepted(&project, "STO-02");
    remove_story(&project, "STO-01");
    for command in [&REPORT, &SOURCES] {
        let (code, stdout, stderr) = run(&project, command);
        assert_eq!(code, 1, "{command:?}: {stdout}{stderr}");
        assert!(
            stderr.contains("arquivo de história ausente:") && stderr.contains("STO-01.yml"),
            "{command:?}: {stderr}"
        );
    }
}

fn story_block(id: &str, title: &str, value: &str, rest: &str) -> String {
    format!("### {id}: {title}\n\n- Valor: {value}\n{rest}")
}

#[test]
fn rf28_sources_bring_the_story_map_with_the_accept_date() {
    let project = decided_story();
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    accepted(&project, "STO-02");
    let stdout = passes(&project, &SOURCES);
    let first = format!(
        "- Estado: aceita\n- Aceite: {} (chat)\n- Tarefas: TASK-01, TASK-02\n- Critério 1: Dado um dado, quando uma ação, então um resultado (CT-01)\n",
        accept_date(&project, "STO-01")
    );
    let second = format!(
        "- Estado: aceita\n- Aceite: {} (chat)\n- Tarefas: TASK-03, TASK-04\n",
        accept_date(&project, "STO-02")
    );
    let map = format!(
        "\n## Histórias\n\n{}\n{}",
        story_block("STO-01", "Exportar", "Baixa", &first),
        story_block("STO-02", "Agendar", "Chega", &second)
    );
    assert!(stdout.contains(&map), "{map}\n---\n{stdout}");
}

#[test]
fn rf28_cancelled_story_has_no_accept_date() {
    let project = decided_story();
    set_statuses(&project, &["TASK-03", "TASK-04"], "cancelled");
    decide(&project, "STO-02", "accepted");
    spec_status(&project, "implemented");
    let stdout = passes(&project, &SOURCES);
    let cancelled = story_block(
        "STO-02",
        "Agendar",
        "Chega",
        "- Estado: cancelada\n- Aceite: sem aceite\n",
    );
    assert!(stdout.contains(&cancelled), "{stdout}");
    let (tasks, map) = (
        stdout.find("## Tarefas canceladas"),
        stdout.find("## Histórias"),
    );
    assert!(tasks.is_some() && tasks < map, "{stdout}");
}

#[test]
fn rf28_light_content_brings_the_story_table() {
    let project = decided_story();
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    accepted(&project, "STO-02");
    set_light_limit(&project, "10");
    for number in 1..=4 {
        let folder = format!("vostok/work/tasks/SPEC-001/TASK-{number:02}");
        write_file(&project, &format!("{folder}/entrega.md"), "Entregue.\n");
        write_file(&project, &format!("{folder}/tecnico.md"), "Técnico.\n");
    }
    passes(&project, &["finalize", "create", "SPEC-001"]);
    let content = read(&project, "vostok/work/finalize/SPEC-001/content.md");
    let table = format!(
        "### Histórias\n\n| História | Título | Tarefas | Aceite |\n|---|---|---|---|\n| STO-01 | Exportar | TASK-01, TASK-02 | {} (chat) |\n| STO-02 | Agendar | TASK-03, TASK-04 | {} (chat) |\n",
        accept_date(&project, "STO-01"),
        accept_date(&project, "STO-02")
    );
    assert!(content.contains(&table), "{table}\n---\n{content}");
    passes(&project, &["finalize", "validate", "SPEC-001"]);
}
