//! Alertas do `vostok metrics report`: contexto, preparo e saída truncada (SPEC-104, TASK-07).

mod common;

use std::fs;

use common::Project;
use serde_json::Value;

const METRICS_CONFIG: &str = "enabled: true
weights: { input: 1, cache_read: 0.1, cache_write: 2, output: 5 }
active_gap_seconds: 300
alarms:
  coordinator_context: 300000
  prep_share: 0.7
baseline:
  version: 0.15.1
  equivalent_per_task: 1950000
  calls_per_task: 88
  median_context: 200000
  prep_share: 0.54
  questions_per_task: 2.0
";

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

fn metrics_yaml(
    task: Option<&str>,
    equivalent: u64,
    main_context: u64,
    truncated: u64,
    stages: &str,
) -> String {
    let task = task.map_or(String::new(), |id| format!("task: {id}\n"));
    format!(
        "spec: SPEC-900\n{task}source: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\n{stages}\
         calls: 1\nturns: 1\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: 0\nwaits: 0\nwait_seconds: 0\n\
         main_max_context: {main_context}\nmax_context: 500000\ntruncated_outputs: {truncated}\n"
    )
}

fn ct14(project: &Project) {
    let stages = "stages:\n  preparo: { calls: 5, equivalent: 6300 }\n";
    let spec = metrics_yaml(None, 6300, 90000, 0, stages);
    write_metrics(project, "SPEC-900", "spec", &spec);
    let first = metrics_yaml(Some("TASK-01"), 2000, 241000, 0, "");
    write_metrics(project, "SPEC-900", "TASK-01", &first);
    let second = metrics_yaml(Some("TASK-02"), 1700, 100000, 1, "");
    write_metrics(project, "SPEC-900", "TASK-02", &second);
}

#[test]
fn alarms_report_lists_the_three_alerts() {
    let project = Project::new();
    ct14(&project);
    let output = report(&project, &["SPEC-900"]);
    for line in [
        "Alertas",
        "  - contexto acima do teto em SPEC-900/TASK-01: 241000 de 150000",
        "  - preparo acima do teto em SPEC-900: 63% de 50%",
        "  - saída truncada em SPEC-900/TASK-02: 1",
    ] {
        assert!(
            output.lines().any(|candidate| candidate == line),
            "falta a linha {line:?} em:\n{output}"
        );
    }
}

#[test]
fn alarms_json_lists_the_three_alerts() {
    let project = Project::new();
    ct14(&project);
    let output = report(&project, &["SPEC-900", "--json"]);
    let json: Value = serde_json::from_str(&output).expect("JSON válido");
    let alerts = json["alerts"].as_array().expect("lista de alertas");
    assert_eq!(alerts.len(), 3, "{output}");
    assert_eq!(alerts[0]["kind"], "coordinator_context");
    assert_eq!(alerts[0]["scope"], "SPEC-900/TASK-01");
    assert_eq!(alerts[0]["value"], 241000);
    assert_eq!(alerts[0]["limit"], 150000);
    assert_eq!(alerts[1]["kind"], "prep_share");
    assert_eq!(alerts[1]["scope"], "SPEC-900");
    assert_eq!(alerts[1]["value"], 0.63);
    assert_eq!(alerts[1]["limit"], 0.5);
    assert_eq!(alerts[2]["kind"], "truncated_output");
    assert_eq!(alerts[2]["scope"], "SPEC-900/TASK-02");
    assert_eq!(alerts[2]["value"], 1);
    assert_eq!(alerts[2]["limit"], 0);
}

#[test]
fn alarms_limits_come_from_the_config() {
    let project = Project::new();
    ct14(&project);
    let config = project.harness().join("config/metrics.yml");
    fs::write(config, METRICS_CONFIG).expect("gravar a configuração das métricas");
    let at_limit = metrics_yaml(Some("TASK-03"), 0, 300000, 0, "");
    write_metrics(&project, "SPEC-900", "TASK-03", &at_limit);
    let output = report(&project, &["SPEC-900"]);
    assert!(
        output.contains("  - saída truncada em SPEC-900/TASK-02: 1"),
        "{output}"
    );
    assert!(!output.contains("contexto acima do teto"), "{output}");
    assert!(!output.contains("preparo acima do teto"), "{output}");
}
