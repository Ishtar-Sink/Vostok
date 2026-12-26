//! Testes das partes do `context load` e do `task brief`: saída acima do teto dividida em partes
//! pedidas com `--parte`, sem gravar arquivo, e cada arquivo de contexto impresso uma vez.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::cancel_fixture::{write_spec, write_task, TaskSpec};
use common::Project;

const LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;

fn write_map(project: &Project, text: &str) {
    fs::write(project.harness().join("config/context.yml"), text).unwrap();
}

/// Regra do projeto com linhas numeradas até passar de `chars` caracteres.
fn big_rule(project: &Project, name: &str, prefix: &str, chars: usize) -> usize {
    let mut text = String::new();
    let mut lines = 0;
    while text.chars().count() <= chars {
        text.push_str(&format!(
            "{prefix} {lines:05} linha de regra de exemplo para encher o arquivo grande.\n"
        ));
        lines += 1;
    }
    fs::write(
        project.harness().join(format!("rules/project/{name}.md")),
        text,
    )
    .unwrap();
    lines
}

fn brief_task(project: &Project, lines: usize) {
    write_spec(project, "planned");
    write_task(
        project,
        &TaskSpec {
            id: "TASK-01",
            status: "in_progress",
            depends_on: &[],
            closes_after: &[],
            covers: &["RF-01"],
        },
    );
    let dir = project.harness().join("work/tasks/SPEC-001/TASK-01");
    fs::create_dir_all(dir.join("evidencias/baseline")).unwrap();
    let mut execution = String::from(
        "### Ler\n\n- x\n\n### Mudar\n\n- `src/a.txt` (alterar): motivo\n\n### Passos\n\n",
    );
    for i in 1..=lines {
        execution.push_str(&format!(
            "{i:04}. passo de exemplo com texto suficiente para encher a saída do teste.\n"
        ));
    }
    fs::write(dir.join("execucao.md"), execution).unwrap();
}

fn context(project: &Project, args: &[&str]) -> Output {
    let mut command = project.vostok();
    command.args(["context", "load"]).args(args);
    command.output().unwrap()
}

fn brief(project: &Project, extra: &[&str]) -> Output {
    let mut command = project.vostok();
    command
        .args(["task", "brief", "SPEC-001", "TASK-01"])
        .args(extra);
    command.output().unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap()
}

fn last_line(text: &str) -> &str {
    text.trim_end_matches('\n').rsplit('\n').next().unwrap()
}

fn assert_under_limit(text: &str) {
    let chars = text.chars().count();
    assert!(chars <= LIMIT, "saída com {chars} caracteres");
}

fn assert_no_saved_output(project: &Project) {
    let dir = project.harness().join(".state/saidas");
    let saved: Vec<_> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".txt"))
        .collect();
    assert!(saved.is_empty(), "arquivo gravado em {}", dir.display());
}

/// Total de partes lido de `(parte 1 de M)` na primeira linha.
fn total_parts(text: &str) -> u32 {
    let line = first_line(text);
    let start = line.find(" de ").unwrap() + " de ".len();
    line[start..].trim_end_matches(')').parse().unwrap()
}

fn enormous_project() -> (Project, usize) {
    let project = Project::new();
    let lines = big_rule(&project, "enorme", "e", 30_000);
    write_map(&project, "required:\n  - rules/project/enorme.md\n");
    (project, lines)
}

#[test]
fn partes_context_load_divide_entre_arquivos() {
    let project = Project::new();
    big_rule(&project, "grande-a", "a", 20_000);
    big_rule(&project, "grande-b", "b", 20_000);
    write_map(
        &project,
        "required:\n  - rules/project/language.md\nskills:\n  plan-tasks:\n    - rules/project/grande-a.md\n    - rules/project/grande-b.md\n",
    );
    let first = stdout(&context(&project, &["--skill", "plan-tasks"]));
    assert_under_limit(&first);
    assert_eq!(first_line(&first), "# Contexto adicional (parte 1 de 2)");
    assert!(first.contains("--- arquivo: rules/project/grande-a.md ---"));
    assert!(!first.contains("grande-b.md"));
    assert_eq!(
        last_line(&first),
        "Continua: rode `vostok context load --skill plan-tasks --parte 2` e leia a saída inteira."
    );
    let second = stdout(&context(
        &project,
        &["--skill", "plan-tasks", "--parte", "2"],
    ));
    assert_under_limit(&second);
    assert_eq!(first_line(&second), "# Contexto adicional (parte 2 de 2)");
    assert!(second.contains("--- arquivo: rules/project/grande-b.md ---"));
    assert!(!second.contains("Continua:"));
    assert_no_saved_output(&project);
}

#[test]
fn partes_arquivo_maior_que_o_teto_continua_na_parte_seguinte() {
    let (project, lines) = enormous_project();
    let first = stdout(&context(&project, &[]));
    let second = stdout(&context(&project, &["--parte", "2"]));
    assert_under_limit(&first);
    assert_under_limit(&second);
    assert!(
        last_line(&first).contains("--parte 2"),
        "{}",
        last_line(&first)
    );
    let both = format!("{first}{second}");
    for i in 0..lines {
        let marker = format!("e {i:05} ");
        assert_eq!(both.matches(&marker).count(), 1, "linha {i}");
    }
}

#[test]
fn partes_parte_inexistente_diz_o_total_e_a_ultima() {
    let (project, _) = enormous_project();
    let output = context(&project, &["--parte", "9"]);
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("a saída tem 2 partes"), "{err}");
    assert!(
        err.contains("a última é `vostok context load --parte 2`"),
        "{err}"
    );
}

#[test]
fn partes_arquivo_repetido_sai_uma_vez() {
    let project = Project::new();
    write_map(
        &project,
        "required:\n  - rules/agent\n  - rules/agent/writing.md\nskills:\n  plan-tasks:\n    - rules/agent/writing.md\n    - rules/agent\n    - personas/arquiteto.md\n",
    );
    let writing = "--- arquivo: rules/agent/writing.md ---";
    let required = stdout(&context(&project, &[]));
    assert_eq!(required.matches(writing).count(), 1);
    let skill = stdout(&context(
        &project,
        &["--skill", "plan-tasks", "--persona", "arquiteto"],
    ));
    assert_eq!(skill.matches(writing).count(), 1);
    assert_eq!(
        skill
            .matches("--- arquivo: personas/arquiteto.md ---")
            .count(),
        1
    );
}

#[test]
fn partes_saida_que_cabe_sai_sem_marca() {
    let project = Project::new();
    write_map(&project, "required:\n  - rules/project/language.md\n");
    let whole = stdout(&context(&project, &[]));
    assert!(
        !first_line(&whole).contains("(parte"),
        "{}",
        first_line(&whole)
    );
    assert_eq!(whole, stdout(&context(&project, &["--parte", "1"])));
    let output = context(&project, &["--parte", "2"]);
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("a saída tem 1 parte"), "{err}");
}

#[test]
fn partes_task_brief_divide_entre_secoes() {
    let project = Project::new();
    brief_task(&project, 310);
    let first = stdout(&brief(&project, &[]));
    assert_under_limit(&first);
    assert_eq!(
        first_line(&first),
        "# Briefing da TASK-01 da SPEC-001 (parte 1 de 2)"
    );
    assert!(first.contains("# Roteiro"));
    assert!(!first.contains("# Tarefa"));
    assert_eq!(
        last_line(&first),
        "Continua: rode `vostok task brief SPEC-001 TASK-01 --parte 2` e leia a saída inteira."
    );
    let second = stdout(&brief(&project, &["--parte", "2"]));
    assert_under_limit(&second);
    assert!(first_line(&second).contains("(parte 2 de 2)"));
    assert_eq!(second.lines().nth(1), Some("# Tarefa"));
    assert_no_saved_output(&project);
}

#[test]
fn partes_task_brief_secao_maior_que_o_teto_corta_entre_linhas() {
    let project = Project::new();
    brief_task(&project, 600);
    let first = stdout(&brief(&project, &[]));
    let total = total_parts(&first);
    let mut all = String::new();
    for part in 1..=total {
        let text = stdout(&brief(&project, &["--parte", &part.to_string()]));
        assert_under_limit(&text);
        all.push_str(&text);
    }
    for i in 1..=600 {
        let marker = format!("{i:04}. passo");
        assert_eq!(all.matches(&marker).count(), 1, "passo {i}");
    }
    assert!(!Path::new(&project.harness().join(".state/saidas/x")).exists());
}
