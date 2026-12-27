//! Tarefas do formato novo, com e sem git, para a revisão do código (SPEC-130, TASK-07).

use std::process::Command;

use super::advancing::{self, SPEC_FILE, TASK_DIR};
use super::closing;
use super::detail_fixture::{set_status, write_file};
use super::task_format::set_format;
use super::Project;

pub const TASK: &str = "TASK-01";
pub const FOLDER: &str = "SPEC-001/TASK-01";
pub const NO_FINDINGS: &str = "Nenhum achado.\n";
pub const HEADER: &str = "| # | Severidade | Onde | Problema | Sugestão | Muda o escopo |";
const RULE: &str = "|---|---|---|---|---|---|";
const SPEC_BODY: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n\n## Requisitos\n\n| ID | Requisito |\n|---|---|\n| RF-01 | O arquivo ganha a segunda linha. |\n| RF-02 | Requisito de outra tarefa. |\n\n## Casos de teste\n\n| ID | Caso |\n|---|---|\n| CT-01 | Ler o arquivo mostra as duas linhas. |\n";
const EXECUTION: &str = "### Mudar\n\n- `a.txt` (alterar): segunda linha.\n\n### Decisões\n\n| Decisão | Motivo |\n|---|---|\n| Um arquivo | Basta |\n\n### Passos\n\n1. Acrescente a linha.\n";
const DELIVERY: &str = "## O que foi executado\n\nO arquivo mostra as duas linhas.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nO log mostra as duas linhas.\n";
const FROM_VERIFY: &str = "### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\n# evidência: testes.txt\necho passou\n```\n\n### Evidências\n\n- `testes.txt` (automática, da verificação)\n  - Trecho: a linha `passou`.\n  - Cobre: RF-01, CT-01\n";
const FROM_COMMAND: &str = "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Trecho: a linha `a`.\n  - Cobre: RF-01\n";

/// Código de saída, stdout e stderr.
pub type Output = (i32, String, String);

/// Roda o comando e imprime tudo: a saída do teste é a evidência da tarefa.
pub fn shown(project: &Project, args: &[&str], input: Option<&str>) -> Output {
    let mut command = project.vostok();
    command.args(args);
    if let Some(input) = input {
        println!("\nentrada:\n{input}");
        command.write_stdin(input.to_string());
    }
    let output = command.output().unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Cria o repositório com tudo no primeiro commit e devolve o hash dele.
pub fn git_base(project: &Project) -> String {
    git(project, &["init", "-q"]);
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "base"]);
    git(project, &["rev-parse", "HEAD"])
}

fn write_part(project: &Project, name: &str, text: &str) {
    write_file(project, &format!("{TASK_DIR}/{name}"), text);
}

/// Tarefa do formato novo já executada: `a.txt` ganhou uma linha depois do baseline.
pub fn executed(git: bool) -> Project {
    let project = advancing::project_for("[]");
    write_file(&project, SPEC_FILE, SPEC_BODY);
    write_file(&project, "a.txt", "um\n");
    let state = advancing::state_of(TASK, "in_progress");
    let state = format!("{state}covers: [RF-01, CT-01]\n");
    advancing::write_task_folder(&project, TASK, &state, &advancing::BASE);
    set_format(&project, FOLDER, true);
    write_part(&project, "execucao.md", EXECUTION);
    write_part(&project, "verificacao.md", FROM_VERIFY);
    write_part(&project, "entrega.md", DELIVERY);
    if git {
        git_base(&project);
    }
    advancing::ok(&project, &["task", "baseline", "SPEC-001", TASK]);
    write_file(&project, "a.txt", "um\ndois\n");
    set_status(&project, TASK, "executed");
    project
}

/// Tarefa do formato novo em execução na onda 1, com o arquivo dela já criado.
pub fn running_wave(git: bool) -> Project {
    let project = closing::project("[]");
    closing::add(&project, TASK, closing::PASSING);
    set_format(&project, FOLDER, true);
    write_part(&project, "verificacao.md", FROM_COMMAND);
    if git {
        git_base(&project);
    }
    closing::start(&project, TASK);
    write_file(&project, "novo.txt", "novo\n");
    project
}

/// Tabela de achados a partir de (severidade, escopo).
pub fn findings(rows: &[(&str, &str)]) -> String {
    let mut text = format!("{HEADER}\n{RULE}\n");
    for (index, (severity, scope)) in rows.iter().enumerate() {
        let number = index + 1;
        text.push_str(&format!(
            "| {number} | {severity} | a.txt:1 | Problema {number} | Sugestão {number} | {scope} |\n"
        ));
    }
    text
}

fn review(action: &str, extra: &[&str]) -> Vec<String> {
    let base = [
        "review",
        action,
        "diff",
        "SPEC-001",
        TASK,
        "--persona",
        "revisor",
    ];
    base.iter()
        .chain(extra)
        .map(|arg| arg.to_string())
        .collect()
}

fn run_review(project: &Project, args: &[String], input: Option<&str>) -> Output {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    shown(project, &args, input)
}

pub fn brief(project: &Project, extra: &[&str]) -> Output {
    run_review(project, &review("brief", extra), None)
}

pub fn record(project: &Project, input: &str, extra: &[&str]) -> Output {
    run_review(project, &review("record", extra), Some(input))
}

pub fn decide(project: &Project, number: &str, decision: &str, reason: Option<&str>) -> Output {
    let mut extra = vec![number, decision];
    if let Some(reason) = reason {
        extra.extend(["--motivo", reason]);
    }
    run_review(project, &review("decide", &extra), None)
}

/// Troca o bloco `review` do `main.yml`; vazio tira o bloco.
pub fn set_review(project: &Project, block: &str) {
    let path = project.harness().join("config/main.yml");
    let current = std::fs::read_to_string(&path).unwrap();
    let mut inside = false;
    let kept: String = current
        .lines()
        .filter(|line| {
            inside = *line == "review:" || (inside && line.starts_with(' '));
            !inside
        })
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(path, format!("{kept}\n{block}\n")).unwrap();
}

/// O texto está na saída; a falha mostra a saída inteira.
#[track_caller]
pub fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
pub fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{text}"
    );
}
