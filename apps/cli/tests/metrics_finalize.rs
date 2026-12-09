//! Linhas de consumo no bloco de métricas do documento final (SPEC-104, TASK-08).

mod common;

use std::fs;

use common::Project;

const SPEC_YAML: &str = concat!(
    "spec: SPEC-001\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\nstages:\n",
    "  preparo: { calls: 160, equivalent: 4200000 }\n",
    "  fechamento: { calls: 13, equivalent: 500000 }\n",
    "calls: 173\nturns: 0\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\nequivalent: 4700000\n",
    "active_seconds: 0\nwaits: 0\nwait_seconds: 0\nmax_context: 0\ntruncated_outputs: 0\n",
);

fn finalized_spec(project: &Project) {
    let specs = project.harness().join("work/specs/refined");
    fs::create_dir_all(&specs).expect("criar a pasta das specs");
    let spec = "---\nid: SPEC-001\ntitle: Exemplo\nstatus: implemented\n---\n\n# Exemplo\n";
    fs::write(specs.join("SPEC-001-exemplo.md"), spec).expect("gravar a spec");
    let tasks = project.harness().join("work/tasks/SPEC-001");
    fs::create_dir_all(&tasks).expect("criar a pasta das tarefas");
    for id in ["TASK-01", "TASK-02"] {
        let task = format!(
            "---\nid: {id}\ntitle: Tarefa\nstatus: done\n---\n\n# {id}: Tarefa\n\n## Execução\n\n\
             ### Evidências\n\nNão se aplica.\n\n## Registro de execução\n\n\
             | # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\
             | 1 | 2026-12-01 | conclusão | done | ok |\n"
        );
        fs::write(tasks.join(format!("{id}.md")), task).expect("gravar a tarefa");
    }
}

fn write_metrics(project: &Project, name: &str, yaml: &str) {
    let dir = project.harness().join("work/metrics/SPEC-001");
    fs::create_dir_all(&dir).expect("criar a pasta de métricas");
    fs::write(dir.join(format!("{name}.yml")), yaml).expect("gravar as métricas");
}

fn task_yaml(task: &str, calls: u64, equivalent: u64) -> String {
    format!(
        "spec: SPEC-001\ntask: {task}\nsource: transcript\nversion: 0.16.0\nversions_seen: [0.16.0]\n\
         calls: {calls}\nturns: 0\ninput: 0\ncache_read: 0\ncache_write: 0\noutput: 0\n\
         equivalent: {equivalent}\nactive_seconds: 0\nwaits: 0\nwait_seconds: 0\n\
         max_context: 0\ntruncated_outputs: 0\n"
    )
}

fn metrics_block(project: &Project) -> String {
    let output = project
        .vostok()
        .args(["finalize", "sources", "SPEC-001"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(output).expect("stdout em UTF-8");
    let mut lines = out.lines().skip_while(|line| *line != "## Métricas");
    let mut block = vec![lines
        .next()
        .unwrap_or_else(|| panic!("sem métricas em:\n{out}"))];
    block.push(lines.next().unwrap_or(""));
    block.extend(lines.take_while(|line| !line.is_empty()));
    block.join("\n")
}

fn assert_lines(block: &str, expected: &[&str]) {
    for line in expected {
        assert!(
            block.lines().any(|candidate| candidate == *line),
            "falta a linha {line:?} em:\n{block}"
        );
    }
}

#[test]
fn finalize_metrics_consumption_lines_only_with_metrics() {
    let project = Project::new();
    finalized_spec(&project);
    let before = metrics_block(&project);
    assert!(!before.contains("- Consumo:"), "{before}");
    assert!(!before.contains("- Por tarefa:"), "{before}");
    write_metrics(&project, "TASK-01", &task_yaml("TASK-01", 44, 1150000));
    write_metrics(&project, "TASK-02", &task_yaml("TASK-02", 44, 1150000));
    write_metrics(&project, "spec", SPEC_YAML);
    let block = metrics_block(&project);
    assert_lines(
        &block,
        &[
            "- Consumo: 7 mi tokens equivalentes (preparo 60%, execução 33%, fechamento 7%), 261 chamadas",
            "- Por tarefa: 1,15 mi tokens equivalentes e 44 chamadas (antes: 1,95 mi e 88)",
        ],
    );
    let situation = block.find("- Situação:").expect("linha da situação");
    let consumption = block.find("- Consumo:").expect("linha do consumo");
    assert!(situation < consumption, "{block}");
}

#[test]
fn finalize_metrics_small_numbers_use_thousands_and_singular() {
    let project = Project::new();
    finalized_spec(&project);
    write_metrics(&project, "TASK-01", &task_yaml("TASK-01", 1, 5000));
    let block = metrics_block(&project);
    assert_lines(
        &block,
        &[
            "- Consumo: 5 mil tokens equivalentes (preparo 0%, execução 100%, fechamento 0%), 1 chamada",
            "- Por tarefa: 5 mil tokens equivalentes e 1 chamada (antes: 1,95 mi e 88)",
        ],
    );
}
