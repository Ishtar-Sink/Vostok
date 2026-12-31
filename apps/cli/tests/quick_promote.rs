//! Promover a tarefa avulsa a spec (SPEC-108, TASK-05).

mod common;

use common::detail_fixture::write_file;
use common::task_format::legacy_templates;
use common::Project;

const QUICK: &str = "vostok/work/tasks/QT-001";
const DRAFTS: &str = "vostok/work/specs/draft";
const SEQUENCES: &str = "vostok/config/sequences.yml";
const PROMOTE: [&str; 7] = [
    "task",
    "promote",
    "QT-001",
    "--reason",
    "dois grupos",
    "--pedido",
    "pode promover",
];
const EXECUTION: &str = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. `a.txt` (alterar): escreva dois.\n";
const CONTEXT: &str = "## Contexto\n\nPromovida da tarefa avulsa QT-001. Motivo: dois grupos\n\n### Pedido\n\ntrocar o rótulo X\n\n### Pronto quando\n\nO rótulo mostra Y.\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. `a.txt` (alterar): escreva dois.\n\n## Recursos";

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

#[track_caller]
fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

#[track_caller]
fn refused(project: &Project, args: &[&str], message: &str) {
    let (code, _, stderr) = run_vostok(project, args);
    assert_eq!(code, 1, "{args:?}\n{stderr}");
    assert_has(&stderr, message);
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

fn has_line(text: &str, expected: &str) -> bool {
    text.lines().any(|line| line == expected)
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        has_line(text, expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

fn read(project: &Project, relative: &str) -> String {
    std::fs::read_to_string(project.root().join(relative)).unwrap()
}

fn state(project: &Project) -> String {
    read(project, &format!("{QUICK}/estado.yml"))
}

fn new_quick(request: &str) -> Project {
    let project = Project::new();
    legacy_templates(&project);
    write_file(&project, "a.txt", "um\n");
    passes(
        &project,
        &["task", "new", "Corrigir rótulo", "--request", request],
    );
    project
}

fn detailed() -> Project {
    let project = new_quick("trocar o rótulo X");
    write_file(&project, &format!("{QUICK}/execucao.md"), EXECUTION);
    let readme = format!("{QUICK}/README.md");
    let text = read(&project, &readme);
    assert_has(&text, "#{TASK_DONE_WHEN}");
    let filled = text.replace("#{TASK_DONE_WHEN}", "O rótulo mostra Y.");
    write_file(&project, &readme, &filled);
    project
}

fn drafts(project: &Project) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(project.root().join(DRAFTS))
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("SPEC-"))
        .collect();
    names.sort();
    names
}

fn draft(project: &Project) -> String {
    let names = drafts(project);
    assert_eq!(names.len(), 1, "{names:?}");
    let path = format!("{DRAFTS}/{}", names[0]);
    let text = read(project, &path);
    println!("\n--- {path}\n{text}");
    text
}

fn specs_sequence(project: &Project) -> String {
    read(project, SEQUENCES)
        .lines()
        .find(|line| line.starts_with("specs:"))
        .expect("linha specs:")
        .to_string()
}

/// Recusa sem deixar rastro: sem rascunho, com a numeração e o estado de antes.
#[track_caller]
fn refuses_untouched(project: &Project, message: &str) {
    let before = (specs_sequence(project), state(project));
    refused(project, &PROMOTE, message);
    assert_eq!(drafts(project), Vec::<String>::new());
    assert_eq!((specs_sequence(project), state(project)), before);
}

#[test]
fn promote_creates_the_draft_and_marks_the_quick_task() {
    let project = detailed();
    assert_line(&passes(&project, &PROMOTE), "Promovida: QT-001 → SPEC-001");
    assert_eq!(drafts(&project), ["SPEC-001-corrigir-rotulo.md"]);
    let text = draft(&project);
    for line in [
        "id: SPEC-001",
        "status: draft",
        "promoted_from: QT-001",
        "## Recursos",
    ] {
        assert_line(&text, line);
    }
    assert_has(&text, CONTEXT);
    assert!(!text.contains("_Insira o contexto"), "{text}");
    let state = state(&project);
    assert_line(&state, "status: promoted");
    assert_line(&state, "promoted_to: SPEC-001");
    assert_has(
        &read(&project, &format!("{QUICK}/registro.md")),
        "| promoção | promoted | SPEC-001; motivo: dois grupos; pedido: pode promover |",
    );
}

#[test]
fn promote_carries_the_subtasks() {
    let project = detailed();
    let list = "- SUB-01: Um\n  - Teste: `test um`\n  - Arquivos do teste: `a.rs`\n  - Passos: 1\n- SUB-02: Dois\n  - Prova: `true`\n  - Motivo: texto\n  - Passos: 2";
    let execution = format!("{EXECUTION}\n### Subtarefas\n\n{list}\n");
    write_file(&project, &format!("{QUICK}/execucao.md"), &execution);
    passes(&project, &PROMOTE);
    let section = format!("\n\n### Subtarefas\n\n{list}\n\n## Recursos");
    assert_has(
        &draft(&project),
        &CONTEXT.replace("\n\n## Recursos", &section),
    );
}

#[test]
fn promote_numbers_like_spec_new() {
    let project = detailed();
    assert_has(
        &passes(&project, &["spec", "new", "Outra"]),
        "SPEC-001 criada em",
    );
    assert_line(&passes(&project, &PROMOTE), "Promovida: QT-001 → SPEC-002");
    assert_has(
        &passes(&project, &["spec", "new", "Mais uma"]),
        "SPEC-003 criada em",
    );
}

#[test]
fn promote_marks_the_sections_not_filled() {
    let project = new_quick("trocar");
    passes(&project, &PROMOTE);
    let text = draft(&project);
    for title in ["Pronto quando", "Mudar", "Passos"] {
        assert_has(&text, &format!("### {title}\n\nNão preenchido na avulsa."));
    }
    assert!(!text.contains("#{"), "{text}");
}

#[test]
fn promote_keeps_request_headings_below_the_context() {
    let project = new_quick("linha um\n\n## Detalhe\nlinha dois");
    passes(&project, &PROMOTE);
    let text = draft(&project);
    assert_line(&text, "##### Detalhe");
    assert!(!has_line(&text, "## Detalhe"), "{text}");
    assert!(text.find("##### Detalhe") < text.find("\n## Recursos"));
}

#[test]
fn promote_help_shows_the_options() {
    let help = passes(&Project::new(), &["task", "promote", "--help"]);
    assert_has(&help, "--reason <PORQUÊ>");
    assert_has(&help, "--pedido <PALAVRAS>");
}

#[test]
fn refuses_closed_quick_task() {
    for status in ["done", "cancelled", "promoted"] {
        let project = detailed();
        let before = state(&project);
        assert_line(&before, "status: pending");
        let closed = before.replace("status: pending", &format!("status: {status}"));
        write_file(&project, &format!("{QUICK}/estado.yml"), &closed);
        refuses_untouched(
            &project,
            &format!("a QT-001 está {status}; tarefa concluída, cancelada ou promovida não é promovida; nada foi criado"),
        );
    }
}

#[test]
fn refuses_missing_reason_or_user_words() {
    let project = detailed();
    let sequence = specs_sequence(&project);
    let base = ["task", "promote", "QT-001", "--reason"];
    for (rest, message) in [
        (
            &["  ", "--pedido", "y"][..],
            "a promoção precisa do porquê em --reason",
        ),
        (
            &["x"],
            "a promoção precisa das palavras do usuário em --pedido",
        ),
        (
            &["x", "--pedido", "  "],
            "--pedido vazio; escreva as palavras do usuário",
        ),
    ] {
        refused(&project, &[&base[..], rest].concat(), message);
    }
    refused(
        &project,
        &[
            "task", "promote", "SPEC-001", "--reason", "x", "--pedido", "y",
        ],
        "'SPEC-001' não é uma tarefa avulsa",
    );
    assert_eq!(drafts(&project), Vec::<String>::new());
    assert_eq!(specs_sequence(&project), sequence);
}

#[test]
fn refuses_and_undoes_when_marking_fails() {
    let project = detailed();
    write_file(
        &project,
        &format!("{QUICK}/registro.md"),
        "## Registro de execução\n",
    );
    refuses_untouched(&project, "o rascunho foi removido e nada mudou");
}
