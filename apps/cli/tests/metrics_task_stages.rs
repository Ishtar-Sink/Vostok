//! Preparo e execução de cada tarefa no relatório e o alerta por tarefa (SPEC-123, TASK-07).

mod common;

use std::fs;

use common::Project;
use serde_json::Value;

const SCOPE_02: &str = "SPEC-900/TASK-02";
const ALERT_PREFIX: &str = "  - preparo acima da execução em";

fn write_metrics(project: &Project, spec: &str, name: &str, yaml: &str) {
    let dir = project.harness().join("work/metrics").join(spec);
    fs::create_dir_all(&dir).expect("criar a pasta de métricas");
    fs::write(dir.join(format!("{name}.yml")), yaml).expect("gravar as métricas");
}

fn report(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["metrics", "report"])
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn task_yaml(task: &str, equivalent: u64, prep: Option<u64>) -> String {
    let stages = prep.map_or(String::new(), |value| {
        format!("stages:\n  preparo: {{ calls: 2, equivalent: {value} }}\n")
    });
    format!(
        "spec: SPEC-900\ntask: {task}\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\n{stages}\
         calls: 4\nturns: 2\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: 600\nwaits: 0\nwait_seconds: 0\n\
         max_context: 0\ntruncated_outputs: 0\n"
    )
}

fn write_config(project: &Project, factor: Option<&str>) {
    let factor = factor.map_or(String::new(), |value| {
        format!("  prep_task_factor: {value}\n")
    });
    let text = format!(
        "enabled: true
weights: {{ input: 1, cache_read: 0.1, cache_write: 2, output: 5 }}
active_gap_seconds: 300
alarms:
  coordinator_context: 300000
  prep_share: 0.9
{factor}baseline:
  version: 0.15.1
  equivalent_per_task: 1950000
  calls_per_task: 88
  median_context: 200000
  prep_share: 0.54
  questions_per_task: 2.0
"
    );
    fs::write(project.harness().join("config/metrics.yml"), text).expect("gravar a configuração");
}

fn heavy_prep_task(project: &Project) {
    write_metrics(
        project,
        "SPEC-900",
        "TASK-02",
        &task_yaml("TASK-02", 2_100_000, Some(1_200_000)),
    );
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|candidate| candidate == line)
}

#[test]
fn task_line_shows_prep_and_execution_apart() {
    let project = Project::new();
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-01",
        &task_yaml("TASK-01", 1500, Some(420)),
    );
    let text = report(&project, &["SPEC-900"]);
    let line = "  TASK-01 (0.16.0): preparo 420 · execução 1080 · tokens equivalentes 1500 · chamadas 4 · turnos 2 · tempo ativo 600 s · esperas 0 · voltas 0 · retrabalho 0";
    assert!(has_line(&text, line), "falta a linha em:\n{text}");
}

#[test]
fn task_without_stages_is_all_execution() {
    let project = Project::new();
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-01",
        &task_yaml("TASK-01", 900, None),
    );
    let text = report(&project, &["SPEC-900"]);
    assert!(
        text.contains("preparo 0 · execução 900 · tokens equivalentes 900"),
        "{text}"
    );
}

#[test]
fn spec_stages_add_the_task_prep_to_the_spec_prep() {
    let project = Project::new();
    let spec = "spec: SPEC-900\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\n\
        stages:\n  preparo: { calls: 3, equivalent: 1500 }\n  fechamento: { calls: 1, equivalent: 500 }\n\
        calls: 4\nturns: 2\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
        equivalent: 2000\nactive_seconds: 0\nwaits: 0\nwait_seconds: 0\n\
        max_context: 0\ntruncated_outputs: 0\n";
    write_metrics(&project, "SPEC-900", "spec", spec);
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-01",
        &task_yaml("TASK-01", 1000, Some(250)),
    );
    let text = report(&project, &["SPEC-900"]);
    let line = "  etapas: preparo 58% · execução 25% · fechamento 17%";
    assert!(has_line(&text, line), "falta a linha em:\n{text}");
}

#[test]
fn json_tasks_carry_prep_and_execution() {
    let project = Project::new();
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-01",
        &task_yaml("TASK-01", 1500, Some(420)),
    );
    let json: Value =
        serde_json::from_str(&report(&project, &["SPEC-900", "--json"])).expect("JSON");
    let task = &json["specs"][0]["tasks"][0];
    assert_eq!(task["preparo"], 420, "{json}");
    assert_eq!(task["execucao"], 1080, "{json}");
}

#[test]
fn alert_lists_prep_above_execution_with_both_values() {
    let project = Project::new();
    heavy_prep_task(&project);
    let text = report(&project, &["SPEC-900"]);
    let line = format!("{ALERT_PREFIX} {SCOPE_02}: 1200000 de 900000");
    assert!(has_line(&text, &line), "falta a linha em:\n{text}");
}

#[test]
fn alert_json_has_kind_prep_task() {
    let project = Project::new();
    heavy_prep_task(&project);
    let json: Value =
        serde_json::from_str(&report(&project, &["SPEC-900", "--json"])).expect("JSON");
    let alerts = json["alerts"].as_array().expect("alertas");
    let alert = alerts
        .iter()
        .find(|alert| alert["kind"] == "prep_task")
        .expect("alerta prep_task");
    assert_eq!(alert["scope"], SCOPE_02);
    assert_eq!(alert["value"], 1_200_000);
    assert_eq!(alert["limit"], 900_000);
}

#[test]
fn alert_is_only_a_warning() {
    let project = Project::new();
    heavy_prep_task(&project);
    let output = project
        .vostok()
        .args(["metrics", "report", "SPEC-900"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("stdout em UTF-8");
    assert!(text.contains(ALERT_PREFIX), "{text}");
}

#[test]
fn alert_waits_for_the_task_to_have_execution() {
    let project = Project::new();
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-02",
        &task_yaml("TASK-02", 500_000, Some(500_000)),
    );
    let text = report(&project, &["SPEC-900"]);
    assert!(!text.contains(ALERT_PREFIX), "{text}");
    assert!(text.contains("preparo 500000 · execução 0 ·"), "{text}");
}

#[test]
fn alert_follows_the_factor_from_the_config() {
    let project = Project::new();
    heavy_prep_task(&project);
    write_config(&project, Some("2.0"));
    assert!(!report(&project, &["SPEC-900"]).contains(ALERT_PREFIX));
    write_config(&project, Some("0.5"));
    let text = report(&project, &["SPEC-900"]);
    assert!(
        has_line(
            &text,
            &format!("{ALERT_PREFIX} {SCOPE_02}: 1200000 de 450000")
        ),
        "{text}"
    );
    write_metrics(
        &project,
        "SPEC-900",
        "TASK-03",
        &task_yaml("TASK-03", 1000, Some(500)),
    );
    write_config(&project, Some("1.0"));
    let text = report(&project, &["SPEC-900"]);
    assert!(
        !text.contains(&format!("{ALERT_PREFIX} SPEC-900/TASK-03")),
        "{text}"
    );
}

#[test]
fn invalid_factor_falls_back_to_one() {
    for factor in [Some("abc"), Some("-1"), Some("0"), Some("nan"), None] {
        let project = Project::new();
        heavy_prep_task(&project);
        write_config(&project, factor);
        let text = report(&project, &["SPEC-900"]);
        assert!(
            has_line(
                &text,
                &format!("{ALERT_PREFIX} {SCOPE_02}: 1200000 de 900000")
            ),
            "fator {factor:?}:\n{text}"
        );
    }
}
