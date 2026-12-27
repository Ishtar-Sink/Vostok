//! Briefing e registro do detalhamento da tarefa avulsa (SPEC-129, TASK-01).

mod common;

use common::advancing::{criteria, verification, PASSING, TESTS_PROOF};
use common::cancel_fixture::read_source;
use common::detail_fixture::{set_config, write_file};
use common::task_format::legacy_templates;
use common::Project;

const QUICK: &str = "vostok/work/tasks/QT-001";
const NO_DONE_WHEN: &str = "#{TASK_DONE_WHEN}";
const DONE_WHEN: &str = "O rótulo mostra Y.";
const BRIEF: [&str; 4] = ["task", "detail", "brief", "QT-001"];
const RECORD: [&str; 4] = ["task", "detail", "record", "QT-001"];
const APPROVE: [&str; 4] = ["task", "approve", "approve", "QT-001"];

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run_vostok(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

/// Exige o código 1 e o trecho no stderr; devolve o stdout.
#[track_caller]
fn refused(project: &Project, args: &[&str], expected: &str) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 1, "{args:?}\n{stdout}\n{stderr}");
    assert_has(&stderr, expected);
    stdout
}

fn read(project: &Project, name: &str) -> String {
    read_source(project, &format!("{QUICK}/{name}"))
}

#[track_caller]
fn edit(project: &Project, name: &str, from: &str, to: &str) {
    let text = read(project, name);
    assert_has(&text, from);
    write_file(project, &format!("{QUICK}/{name}"), &text.replace(from, to));
}

fn field(project: &Project, key: &str) -> String {
    read(project, "estado.yml")
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn detail_rows(project: &Project) -> usize {
    read(project, "registro.md")
        .lines()
        .filter(|line| line.contains("| detalhamento |"))
        .count()
}

fn new_quick(request: &str) -> Project {
    let project = Project::new();
    legacy_templates(&project);
    set_config(&project, "evidence_review_kinds", "[]");
    write_file(&project, "a.txt", "um\n");
    write_file(&project, "src/rotulo.rs", "fn monta_rotulo() {}\n");
    write_file(&project, "src/tela.rs", "fn tela() {}\n");
    let args = ["task", "new", "Corrigir rótulo", "--request", request];
    passes(&project, &args);
    project
}

fn detailed() -> Project {
    let project = new_quick("trocar o rótulo X");
    let execution = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. `a.txt` (alterar): escreva dois.\n";
    let parts = [
        ("execucao.md", execution.to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Resumo.\n".to_string()),
        ("tecnico.md", "Detalhe.\n".to_string()),
    ];
    for (name, text) in parts {
        write_file(&project, &format!("{QUICK}/{name}"), &text);
    }
    edit(&project, "README.md", NO_DONE_WHEN, DONE_WHEN);
    project
}

/// Nome e conteúdo de cada entrada da pasta da avulsa, para provar que uma recusa não muda nada.
fn snapshot(project: &Project) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(project.root().join(QUICK))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).unwrap_or_default())
        })
        .collect();
    files.sort();
    files
}

#[test]
fn brief_prints_header_request_done_when_and_snippets() {
    let project = new_quick("trocar o rótulo em `src/rotulo.rs`, na função `monta_rotulo`");
    edit(
        &project,
        "README.md",
        NO_DONE_WHEN,
        "A `src/tela.rs` mostra Y.",
    );
    let stdout = passes(&project, &BRIEF);
    for line in [
        "# Briefing do detalhamento da QT-001",
        "Tarefa: QT-001 (padrao)",
        "Contexto: -",
        "## Pedido",
        "## Pronto quando",
        "## Trechos",
    ] {
        assert_line(&stdout, line);
    }
    for part in [
        "Personas: ",
        "Modelo do detalhamento: perfil padrao (",
        "Comando de contexto: vostok context load --skill approve-plan",
        "## Pedido\n\ntrocar o rótulo em `src/rotulo.rs`, na função `monta_rotulo`\n\n",
        "## Pronto quando\n\nA `src/tela.rs` mostra Y.\n\n",
        "- src/rotulo.rs:1-1 (monta_rotulo)",
        "- src/tela.rs (identificadores não encontrados: monta_rotulo; leia o arquivo inteiro)",
    ] {
        assert_has(&stdout, part);
    }
}

#[test]
fn brief_says_when_done_when_is_not_filled() {
    let project = new_quick("trocar o rótulo X");
    let stdout = passes(&project, &BRIEF);
    assert_has(&stdout, "## Pronto quando\n\nNão preenchido: escreva o texto no README.md de QT-001 antes de detalhar.");
    assert_has(&stdout, "Nenhum caminho citado nas linhas cobertas.");
    assert!(!stdout.contains("#{"), "{stdout}");
}

#[test]
fn brief_refuses_readme_without_sections() {
    let project = new_quick("trocar");
    edit(&project, "README.md", "## Pronto quando\n", "## Outro\n");
    let before = snapshot(&project);
    refused(
        &project,
        &BRIEF,
        "o README.md de QT-001 não tem as seções 'Pedido' e 'Pronto quando'; restaure os títulos",
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn record_registers_and_allows_approval() {
    let project = detailed();
    let stdout = passes(&project, &RECORD);
    assert_line(&stdout, "Tarefas válidas: QT-001");
    assert_has(&stdout, "vostok task approve approve QT-001");
    assert_eq!(field(&project, "status"), "pending");
    assert_eq!(detail_rows(&project), 1);
    assert_has(&read(&project, "registro.md"), "| detalhamento | pending |");
    passes(&project, &APPROVE);
    assert_eq!(field(&project, "status"), "approved");
}

#[test]
fn record_refuses_approved_task() {
    let project = detailed();
    passes(&project, &RECORD);
    passes(&project, &APPROVE);
    let before = snapshot(&project);
    refused(
        &project,
        &RECORD,
        "QT-001: status 'approved'; só tarefas 'pending' são detalhadas",
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn record_refuses_incomplete_task() {
    let project = detailed();
    edit(
        &project,
        "execucao.md",
        "### Passos\n\n1. `a.txt` (alterar): escreva dois.\n",
        "### Passos\n",
    );
    let before = snapshot(&project);
    let stdout = refused(&project, &RECORD, "a tarefa QT-001 tem problemas");
    assert!(!stdout.contains("Sinais de promoção"), "{stdout}");
    refused(&project, &RECORD, "a subseção 'Passos' está vazia");
    assert_eq!(snapshot(&project), before);
    assert_eq!(detail_rows(&project), 0);
}

#[test]
fn record_refuses_antecipado_on_quick_task() {
    let project = detailed();
    let before = snapshot(&project);
    let args = [&RECORD[..], &["--antecipado"]].concat();
    refused(
        &project,
        &args,
        "QT-001 é uma tarefa avulsa e não tem dependências; rode sem --antecipado",
    );
    assert_eq!(snapshot(&project), before);
}
