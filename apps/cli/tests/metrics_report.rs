//! `vostok metrics report` por tarefa, spec e projeto, em texto e em JSON (SPEC-104, TASK-05).

mod common;

use std::fs;

use common::{failure_stderr, Project};
use serde_json::Value;

fn write_metrics(project: &Project, spec: &str, name: &str, yaml: &str) {
    let dir = project.harness().join("work/metrics").join(spec);
    fs::create_dir_all(&dir).expect("criar a pasta de métricas");
    fs::write(dir.join(format!("{name}.yml")), yaml).expect("gravar as métricas");
}

fn task_yaml(
    spec: &str,
    task: &str,
    calls: u64,
    turns: u64,
    equivalent: u64,
    active: u64,
    waits: u64,
) -> String {
    format!(
        "spec: {spec}\ntask: {task}\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\n\
         calls: {calls}\nturns: {turns}\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: {active}\nwaits: {waits}\nwait_seconds: 0\n\
         max_context: 0\ntruncated_outputs: 0\n"
    )
}

const SPEC_YAML: &str = concat!(
    "spec: SPEC-900\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\nstages:\n",
    "  preparo: { calls: 3, equivalent: 1500 }\n",
    "  fechamento: { calls: 1, equivalent: 500 }\n",
    "calls: 4\nturns: 1\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\nequivalent: 2000\n",
    "active_seconds: 300\nwaits: 1\nwait_seconds: 0\nmax_context: 0\ntruncated_outputs: 0\n",
);

fn write_task(project: &Project, spec: &str, task: &str, adjustments: u32, rows: &str) {
    let dir = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&dir).expect("criar a pasta da tarefa");
    let state = format!("id: {task}\nspec: {spec}\nstatus: done\nadjustments: {adjustments}\n");
    fs::write(dir.join("estado.yml"), state).expect("gravar o estado");
    let record = format!(
        "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n{rows}"
    );
    fs::write(dir.join("registro.md"), record).expect("gravar o registro");
}

fn write_spec(project: &Project, id: &str, parent: &str) {
    let dir = project.harness().join("work/specs/refined");
    fs::create_dir_all(&dir).expect("criar a pasta das specs");
    let parent = if parent.is_empty() {
        String::new()
    } else {
        format!("parent: {parent}\n")
    };
    let text =
        format!("---\nid: {id}\ntitle: Exemplo\nstatus: planned\n{parent}---\n\n# Exemplo\n");
    fs::write(dir.join(format!("{id}-exemplo.md")), text).expect("gravar a spec");
}

fn write_answers(project: &Project, spec: &str, answers: usize) {
    let dir = project.harness().join("work/decisoes");
    fs::create_dir_all(&dir).expect("criar a pasta das decisões");
    let mut text = String::from(
        "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n",
    );
    for at in 1..=answers {
        text.push_str(&format!(
            "| {at} | 2026-12-01 | resposta | sim | - | chat |\n"
        ));
    }
    text.push_str("| 9 | 2026-12-01 | approve-plan | aprovado | - | chat |\n");
    fs::write(dir.join(format!("{spec}.md")), text).expect("gravar as decisões");
}

const TASK_02_ROWS: &str = "| 1 | 2026-12-01 | começo | in_progress | saiu da fila |\n";

fn ct10(project: &Project) {
    write_spec(project, "SPEC-900", "PRJ-900");
    write_task(
        project,
        "SPEC-900",
        "TASK-01",
        0,
        "| 1 | 2026-12-01T10:00:00Z | testes | failed | tentativa 1 de 2 |\n\
         | 2 | 2026-12-01T10:30:00Z | testes | passed | ok |\n",
    );
    write_task(project, "SPEC-900", "TASK-02", 1, TASK_02_ROWS);
    let task_01 = task_yaml("SPEC-900", "TASK-01", 4, 2, 1000, 600, 1);
    write_metrics(project, "SPEC-900", "TASK-01", &task_01);
    let task_02 = task_yaml("SPEC-900", "TASK-02", 6, 3, 2000, 1200, 0);
    write_metrics(project, "SPEC-900", "TASK-02", &task_02);
    write_metrics(project, "SPEC-900", "spec", SPEC_YAML);
    write_answers(project, "SPEC-900", 2);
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

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|found| found == line)
}

fn assert_lines(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(has_line(text, line), "falta a linha {line:?} em:\n{text}");
    }
}

const SPEC_900_TOTAL: &str = "  total: tokens equivalentes 5000 · chamadas 14 · turnos 6 · \
tempo ativo 2100 s · esperas 2 · voltas 1 · retrabalho 1 · perguntas 2";
const TASK_02_LINE: &str =
    "  TASK-02 (0.16.0): preparo 0 · execução 2000 · tokens equivalentes 2000 · chamadas 6 · turnos 3 · \
tempo ativo 1200 s · esperas 0 · voltas 0 · retrabalho 1";

#[test]
fn report_spec_prints_totals_stages_and_tasks() {
    let project = Project::new();
    ct10(&project);
    let text = report(&project, &["SPEC-900"]);
    assert_lines(
        &text,
        &[
            "SPEC-900 · fonte transcript",
            SPEC_900_TOTAL,
            "  etapas: preparo 30% · execução 60% · fechamento 10%",
            "  TASK-01 (0.16.0): preparo 0 · execução 1000 · tokens equivalentes 1000 · chamadas 4 · turnos 2 · \
             tempo ativo 600 s · esperas 1 · voltas 1 · retrabalho 0",
            TASK_02_LINE,
        ],
    );
}

#[test]
fn report_task_prints_only_that_task() {
    let project = Project::new();
    ct10(&project);
    let text = report(&project, &["SPEC-900", "TASK-02"]);
    assert_lines(&text, &[TASK_02_LINE]);
    assert!(!text.contains("TASK-01 ("), "{text}");
}

#[test]
fn report_rework_counts_refused_evidence_and_blocks() {
    let project = Project::new();
    ct10(&project);
    let rows = "| 1 | 2026-12-01 | rejeição | in_progress | evidência saida.txt rejeitada pelo usuário (sha256 aa) |\n\
                | 2 | 2026-12-01 | bloqueio | blocked | espera TASK-01 |\n";
    write_task(&project, "SPEC-900", "TASK-02", 1, rows);
    let text = report(&project, &["SPEC-900"]);
    let line = text
        .lines()
        .find(|line| line.starts_with("  TASK-02 ("))
        .expect("linha da TASK-02");
    assert!(line.ends_with("voltas 1 · retrabalho 2"), "{line}");
}

#[test]
fn report_project_sums_the_child_specs() {
    let project = Project::new();
    ct10(&project);
    write_spec(&project, "SPEC-901", "PRJ-900");
    let yaml = task_yaml("SPEC-901", "TASK-01", 10, 1, 4000, 100, 0);
    write_metrics(&project, "SPEC-901", "TASK-01", &yaml);
    write_spec(&project, "SPEC-902", "PRJ-901");
    let yaml = task_yaml("SPEC-902", "TASK-01", 99, 1, 99000, 1, 0);
    write_metrics(&project, "SPEC-902", "TASK-01", &yaml);
    let text = report(&project, &["--projeto", "PRJ-900"]);
    assert_lines(
        &text,
        &[
            "PRJ-900 · 2 specs",
            "  total: tokens equivalentes 9000 · chamadas 24 · turnos 7 · tempo ativo 2200 s · \
             esperas 2 · voltas 1 · retrabalho 1 · perguntas 2",
            "SPEC-900 · fonte transcript",
            "SPEC-901 · fonte transcript",
        ],
    );
    assert!(!text.contains("SPEC-902"), "{text}");
}

#[test]
fn report_json_follows_the_contract_with_the_same_numbers() {
    let project = Project::new();
    ct10(&project);
    let json: Value =
        serde_json::from_str(&report(&project, &["SPEC-900", "--json"])).expect("JSON válido");
    assert_eq!(json["scope"], "SPEC-900");
    let spec = &json["specs"][0];
    assert_eq!(
        (&spec["id"], &spec["source"]),
        (&"SPEC-900".into(), &"transcript".into())
    );
    let totals = &spec["totals"];
    let expected = [
        ("calls", 14),
        ("equivalent", 5000),
        ("turns", 6),
        ("active_seconds", 2100),
        ("waits", 2),
        ("loops", 1),
        ("rework", 1),
        ("questions", 2),
    ];
    for (key, value) in expected {
        assert_eq!(totals[key], value, "{key}");
    }
    let stages = &spec["stages"];
    assert_eq!(
        [
            &stages["preparo"],
            &stages["execucao"],
            &stages["fechamento"]
        ],
        [&Value::from(1500), &Value::from(3000), &Value::from(500)]
    );
    let task = &spec["tasks"][0];
    assert_eq!(
        (&task["id"], &task["version"]),
        (&"TASK-01".into(), &"0.16.0".into())
    );
    assert_eq!(
        (&task["equivalent"], &task["calls"]),
        (&1000.into(), &4.into())
    );
    assert_eq!(json["compare"], Value::Array(Vec::new()));
    assert_eq!(json["alerts"], Value::Array(Vec::new()));
}

#[test]
fn report_spec_without_metrics_prints_no_measured_data() {
    let project = Project::new();
    write_spec(&project, "SPEC-904", "");
    let text = report(&project, &["SPEC-904"]);
    assert_lines(
        &text,
        &[
            "SPEC-904 · sem dados medidos",
            "  total: tokens equivalentes sem dado · chamadas sem dado · tempo pelo registro 0 s · \
             voltas 0 · retrabalho 0 · perguntas 0",
        ],
    );
}

#[test]
fn report_tool_without_hooks_counts_from_the_record() {
    let project = Project::new();
    write_spec(&project, "SPEC-903", "");
    let rows = "| 1 | 2026-12-01 | começo | in_progress | saiu da fila |\n\
                | 2 | 2026-12-01T01:00:00Z | testes | failed | tentativa 1 de 2 |\n";
    write_task(&project, "SPEC-903", "TASK-01", 0, rows);
    let text = report(&project, &["SPEC-903"]);
    assert_lines(
        &text,
        &[
            "SPEC-903 · sem dados medidos",
            "  total: tokens equivalentes sem dado · chamadas sem dado · tempo pelo registro 3600 s · \
             voltas 1 · retrabalho 0 · perguntas 0",
            "  TASK-01: tokens equivalentes sem dado · tempo pelo registro 3600 s · voltas 1 · \
             retrabalho 0",
        ],
    );
    let json: Value =
        serde_json::from_str(&report(&project, &["SPEC-903", "--json"])).expect("JSON válido");
    assert_eq!(json["specs"][0]["source"], "none");
    assert_eq!(json["specs"][0]["totals"]["loops"], 1);
}

#[test]
fn report_without_arguments_lists_every_measured_spec() {
    let project = Project::new();
    ct10(&project);
    let yaml = task_yaml("SPEC-901", "TASK-01", 10, 1, 4000, 100, 0);
    write_metrics(&project, "SPEC-901", "TASK-01", &yaml);
    let text = report(&project, &[]);
    let first = text.find("SPEC-900 · fonte transcript").expect("SPEC-900");
    let second = text.find("SPEC-901 · fonte transcript").expect("SPEC-901");
    assert!(first < second, "{text}");
}

#[test]
fn report_unknown_ids_are_refused() {
    let project = Project::new();
    let refuse =
        |args: &[&str]| failure_stderr(project.vostok().args(["metrics", "report"]).args(args));
    assert!(refuse(&["SPEC-999"]).contains("SPEC-999"));
    ct10(&project);
    assert!(refuse(&["SPEC-900", "TASK-09"]).contains("TASK-09"));
    assert!(refuse(&["--projeto", "PRJ-999"]).contains("PRJ-999"));
}
