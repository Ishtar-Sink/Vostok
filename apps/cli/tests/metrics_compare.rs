//! `vostok metrics report --compare` e `--desde`: médias por tarefa entre versões (SPEC-104, TASK-06).

mod common;

use std::fs;

use common::{failure_stderr, Project};
use serde_json::Value;

const CHANGELOG: &str = "# Changelog\n\n## [0.17.0] - 2026-12-20\n\n- Item novo. (SPEC-901)\n\n## [0.16.0] - 2026-12-10\n\n- Item antigo. (SPEC-900)\n";

const METRICS_CONFIG: &str = "enabled: true
weights: { input: 1, cache_read: 0.1, cache_write: 2, output: 5 }
active_gap_seconds: 300
alarms:
  coordinator_context: 150000
  prep_share: 0.5
baseline:
  version: 0.15.1
  tasks: 79
  equivalent_per_task: 6000
  calls_per_task: 60
  median_context: 200000
  prep_share: 0.54
  questions_per_task: 2.0
";

fn write_metrics(project: &Project, spec: &str, name: &str, yaml: &str) {
    let dir = project.harness().join("work/metrics").join(spec);
    fs::create_dir_all(&dir).expect("criar a pasta de métricas");
    fs::write(dir.join(format!("{name}.yml")), yaml).expect("gravar as métricas");
}

fn task_yaml(spec: &str, task: &str, version: &str, equivalent: u64, calls: u64) -> String {
    format!(
        "spec: {spec}\ntask: {task}\nsource: transcript\nversion: {version}\nversions_seen: [{version}]\n\
         calls: {calls}\nturns: 1\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: 0\nwaits: 0\nwait_seconds: 0\n\
         max_context: 0\ntruncated_outputs: 0\n"
    )
}

fn write_task(project: &Project, spec: &str, task: &str, version: &str, totals: (u64, u64)) {
    let yaml = task_yaml(spec, task, version, totals.0, totals.1);
    write_metrics(project, spec, task, &yaml);
}

fn write_changelog(project: &Project) {
    fs::write(project.root().join("CHANGELOG.md"), CHANGELOG).expect("gravar o changelog");
}

fn write_baseline(project: &Project) {
    let path = project.harness().join("config/metrics.yml");
    fs::write(path, METRICS_CONFIG).expect("gravar a configuração das métricas");
}

fn spec_900(project: &Project) {
    write_task(project, "SPEC-900", "TASK-01", "0.16.0", (2000, 20));
    write_task(project, "SPEC-900", "TASK-02", "0.16.0", (4000, 40));
}

fn ct12(project: &Project) {
    spec_900(project);
    write_task(project, "SPEC-901", "TASK-01", "0.17.0", (1500, 15));
    write_changelog(project);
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

fn assert_lines(output: &str, expected: &[&str]) {
    for line in expected {
        assert!(
            output.lines().any(|candidate| candidate == *line),
            "falta a linha {line:?} em:\n{output}"
        );
    }
}

fn comparison_section(output: &str) -> &str {
    let start = output
        .find("Comparação a partir da")
        .unwrap_or_else(|| panic!("sem seção de comparação em:\n{output}"));
    &output[start..]
}

#[test]
fn compare_by_changelog_prints_each_version_and_the_effect() {
    let project = Project::new();
    ct12(&project);
    let output = report(&project, &["--compare", "SPEC-901"]);
    assert_lines(
        &output,
        &[
            "Comparação a partir da 0.17.0",
            "  0.16.0: tarefas 2 · tokens equivalentes por tarefa 3000 · chamadas por tarefa 30",
            "  0.17.0: tarefas 1 · tokens equivalentes por tarefa 1500 · chamadas por tarefa 15",
            "  efeito: tokens equivalentes por tarefa -50% · chamadas por tarefa -50%",
        ],
    );
}

#[test]
fn compare_since_version_matches_the_changelog_result() {
    let project = Project::new();
    ct12(&project);
    let by_changelog = report(&project, &["--compare", "SPEC-901"]);
    let since = report(&project, &["--desde", "0.17.0"]);
    assert_eq!(
        comparison_section(&since),
        comparison_section(&by_changelog)
    );
}

#[test]
fn compare_without_earlier_tasks_uses_the_baseline() {
    let project = Project::new();
    spec_900(&project);
    write_baseline(&project);
    let output = report(&project, &["--desde", "0.16.0"]);
    assert_lines(
        &output,
        &[
            "  0.15.1 (linha de base): tarefas 79 · tokens equivalentes por tarefa 6000 · chamadas por tarefa 60",
            "  0.16.0: tarefas 2 · tokens equivalentes por tarefa 3000 · chamadas por tarefa 30",
            "  efeito: tokens equivalentes por tarefa -50% · chamadas por tarefa -50%",
        ],
    );
}

#[test]
fn compare_json_lists_the_versions_and_the_baseline_flag() {
    let project = Project::new();
    spec_900(&project);
    write_baseline(&project);
    let output = report(&project, &["--desde", "0.16.0", "--json"]);
    let json: Value = serde_json::from_str(&output).expect("JSON válido");
    let compare = &json["compare"];
    assert_eq!(compare[0]["version"], "0.15.1");
    assert_eq!(compare[0]["baseline"], true);
    assert_eq!(compare[0]["tasks"], 79);
    assert_eq!(compare[0]["equivalent_per_task"], 6000);
    assert_eq!(compare[0]["calls_per_task"], 60);
    assert_eq!(compare[1]["version"], "0.16.0");
    assert_eq!(compare[1]["baseline"], false);
    assert_eq!(compare[1]["tasks"], 2);
    assert_eq!(compare[1]["equivalent_per_task"], 3000);
    assert_eq!(compare[1]["calls_per_task"], 30);
}

#[test]
fn compare_spec_missing_from_changelog_is_refused() {
    let project = Project::new();
    ct12(&project);
    let refuse = |project: &Project| {
        failure_stderr(
            project
                .vostok()
                .args(["metrics", "report", "--compare", "SPEC-902"]),
        )
    };
    let stderr = refuse(&project);
    assert!(stderr.contains("SPEC-902"), "{stderr}");
    assert!(stderr.contains("--desde <VERSÃO>"), "{stderr}");
    fs::remove_file(project.root().join("CHANGELOG.md")).expect("apagar o changelog");
    let stderr = refuse(&project);
    assert!(stderr.contains("--desde <VERSÃO>"), "{stderr}");
}

#[test]
fn compare_uses_the_last_version_of_each_task() {
    let project = Project::new();
    let moved = task_yaml("SPEC-900", "TASK-01", "0.17.0", 2000, 20)
        .replace("versions_seen: [0.17.0]", "versions_seen: [0.16.0, 0.17.0]");
    write_metrics(&project, "SPEC-900", "TASK-01", &moved);
    write_task(&project, "SPEC-900", "TASK-02", "0.16.0", (4000, 40));
    let output = report(&project, &["--desde", "0.17.0"]);
    assert!(output.contains("  0.17.0: tarefas 1 ·"), "{output}");
    assert!(output.contains("  0.16.0: tarefas 1 ·"), "{output}");
}

#[test]
fn compare_beta_comes_before_the_stable_version() {
    let project = Project::new();
    write_task(&project, "SPEC-900", "TASK-01", "1.0.0", (1000, 10));
    write_task(&project, "SPEC-901", "TASK-01", "1.0.0-beta.1", (2000, 20));
    let output = report(&project, &["--desde", "1.0.0"]);
    let rows: Vec<&str> = comparison_section(&output)
        .lines()
        .skip(1)
        .take(3)
        .collect();
    assert_eq!(
        rows,
        [
            "  1.0.0-beta.1: tarefas 1 · tokens equivalentes por tarefa 2000 · chamadas por tarefa 20",
            "  1.0.0: tarefas 1 · tokens equivalentes por tarefa 1000 · chamadas por tarefa 10",
            "  efeito: tokens equivalentes por tarefa -50% · chamadas por tarefa -50%",
        ]
    );
}
