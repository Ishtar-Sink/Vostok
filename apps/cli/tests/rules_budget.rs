//! Medida do required e dos mapas de skill no `vostok rules` (SPEC-106 RF-26 a RF-28, CT-11, CT-13 a CT-16).

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use common::approval::version_in;
use common::{failure_stderr, Project};

fn context_map(project: &Project) -> PathBuf {
    project.harness().join("config/context.yml")
}

fn replace_in_map(project: &Project, from: &str, to: &str) {
    let path = context_map(project);
    let map = fs::read_to_string(&path).expect("ler o mapa");
    assert!(map.contains(from), "o mapa não tem {from:?}");
    fs::write(&path, map.replacen(from, to, 1)).expect("gravar o mapa");
}

fn add_to_entry(project: &Project, entry_line: &str, item: &str) {
    replace_in_map(project, entry_line, &format!("{entry_line}    - {item}\n"));
}

fn rules_file(project: &Project, name: &str, content: &str) -> String {
    let path = project.root().join(name);
    fs::write(&path, content).expect("gravar o arquivo de regras");
    path.to_string_lossy().into_owned()
}

fn run(project: &Project, args: &[&str]) -> Output {
    project
        .vostok()
        .args(args)
        .output()
        .expect("rodar o vostok")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn write_args<'a>(category: &'a str, input: &'a str, version: &'a str) -> [&'a str; 6] {
    ["rules", "write", category, input, "--version", version]
}

fn shown(project: &Project, category: &str, input: &str) -> String {
    version_in(&stdout(&run(
        project,
        &["rules", "preview", category, input],
    )))
}

fn write_shown(project: &Project, category: &str, input: &str) -> Output {
    let version = shown(project, category, input);
    run(project, &write_args(category, input, &version))
}

fn big_rule() -> String {
    format!(
        "titulo: Grande\nproposito: Regras grandes.\n- {}\n",
        "x".repeat(15_000)
    )
}

#[test]
fn ct13_validate_refuses_a_skill_map_above_the_limit() {
    let project = Project::new();
    add_to_entry(
        &project,
        "  adjust-task:\n",
        "skills/default/approve-plan/SKILL.md",
    );
    let output = run(&project, &["rules", "validate"]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("Erro: o mapa da skill adjust-task soma "),
        "{out}"
    );
    assert!(out.contains("acima do teto de 28.000"), "{out}");
    assert!(out.contains("references/"), "{out}");
}

#[test]
fn validate_refuses_the_required_above_the_limit() {
    let project = Project::new();
    replace_in_map(
        &project,
        "  - context/glossario.md\n",
        "  - context/glossario.md\n  - context/skill-catalog.md\n  - skills/default/approve-plan/SKILL.md\n",
    );
    let output = run(&project, &["rules", "validate"]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("Erro: o required soma "), "{out}");
    assert!(out.contains("acima do teto de 28.000"), "{out}");
}

#[test]
fn ct11_validate_warns_a_repeated_item_and_passes() {
    let project = Project::new();
    add_to_entry(&project, "  plan-tasks:\n", "rules/agent/writing.md");
    let output = run(&project, &["rules", "validate"]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("Aviso: o item rules/agent/writing.md da skill plan-tasks já está no required (rules/agent)."),
        "{out}"
    );
    assert!(out.contains("Regras e mapa válidos."), "{out}");
    let loaded = stdout(&run(
        &project,
        &["context", "load", "--skill", "plan-tasks"],
    ));
    assert_eq!(
        loaded
            .matches("--- arquivo: rules/agent/writing.md ---")
            .count(),
        1
    );
}

#[test]
fn ct14_load_refuses_without_writing() {
    let project = Project::new();
    let input = rules_file(&project, "grande.txt", &big_rule());
    assert!(write_shown(&project, "grande", &input).status.success());
    let before = fs::read(context_map(&project)).expect("ler o mapa");
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["rules", "load", "grande", "plan-tasks"]),
    );
    assert!(
        stderr.contains("Erro: a mudança deixaria o mapa da skill plan-tasks com "),
        "{stderr}"
    );
    assert!(stderr.contains("Nada foi gravado"), "{stderr}");
    assert_eq!(fs::read(context_map(&project)).expect("ler o mapa"), before);
}

#[test]
fn ct15_write_refuses_without_writing() {
    let project = Project::new();
    let small = rules_file(
        &project,
        "curta.txt",
        "titulo: Grande\nproposito: Regras grandes.\n- Regra curta.\n",
    );
    assert!(write_shown(&project, "grande", &small).status.success());
    assert!(run(&project, &["rules", "load", "grande", "plan-tasks"])
        .status
        .success());
    let category = project.harness().join("rules/project/grande.md");
    let before = fs::read(&category).expect("ler a categoria");
    let input = rules_file(&project, "grande.txt", &big_rule());
    let version = shown(&project, "grande", &input);
    let args = write_args("grande", &input, &version);
    let stderr = failure_stderr(project.vostok().args(args));
    assert!(
        stderr.contains("Erro: a mudança deixaria o mapa da skill plan-tasks com "),
        "{stderr}"
    );
    assert!(stderr.contains("Nada foi gravado"), "{stderr}");
    assert_eq!(fs::read(&category).expect("ler a categoria"), before);
}

#[test]
fn ct16_fresh_project_validates_without_errors_or_warnings() {
    let project = Project::new();
    let output = run(&project, &["rules", "validate"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "Regras e mapa válidos.\n");
    let loaded = stdout(&run(
        &project,
        &["context", "load", "--skill", "adjust-plan"],
    ));
    let count = loaded.chars().count();
    assert!(
        count < vostok::output_budget::OUTPUT_LIMIT,
        "adjust-plan com {count} caracteres"
    );
    assert!(!loaded.contains("(parte "));
}
