//! `vostok task new`: a pasta, a numeração e o README da tarefa avulsa (SPEC-108, TASK-02).

mod common;

use std::fs;

use common::task_format::legacy_templates;
use common::Project;

const SEQUENCES: &str = "vostok/config/sequences.yml";
const QUICK: &str = "vostok/work/tasks/QT-001";

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run(project: &Project, args: &[&str]) -> (i32, String, String) {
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

fn read(project: &Project, relative: &str) -> String {
    fs::read_to_string(project.root().join(relative)).unwrap()
}

fn show(project: &Project, relative: &str) -> String {
    let text = read(project, relative);
    println!("--- {relative}\n{text}");
    text
}

fn create(project: &Project) -> (i32, String, String) {
    let request = "trocar o rótulo X";
    run(
        project,
        &["task", "new", "Corrigir rótulo", "--request", request],
    )
}

fn set_key(project: &Project, line: Option<&str>) {
    let mut lines: Vec<String> = read(project, SEQUENCES)
        .lines()
        .filter(|line| !line.starts_with("quick_tasks:"))
        .map(str::to_string)
        .collect();
    lines.extend(line.map(str::to_string));
    fs::write(project.root().join(SEQUENCES), lines.join("\n") + "\n").unwrap();
}

fn drop_key(project: &Project) {
    set_key(project, None);
}

fn make_dir(project: &Project, relative: &str) {
    fs::create_dir_all(project.root().join(relative)).unwrap();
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

#[track_caller]
fn assert_created(project: &Project, id: &str, key_line: &str) {
    let (code, stdout, stderr) = create(project);
    assert_eq!(code, 0, "{stderr}");
    assert_has(&stdout, &format!("Tarefa avulsa {id} criada em "));
    assert_line(&read(project, SEQUENCES), key_line);
}

#[track_caller]
fn assert_nothing_created(project: &Project, sequences: &str) {
    assert!(!project.root().join(QUICK).exists());
    assert_eq!(read(project, SEQUENCES), sequences);
}

#[test]
fn new_creates_the_quick_folder() {
    let project = Project::new();
    legacy_templates(&project);
    let (code, stdout, stderr) = create(&project);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.lines().any(|line| {
        line.starts_with("Tarefa avulsa QT-001 criada em ") && line.ends_with("work/tasks/QT-001")
    }));
    assert!(stdout.lines().any(|line| {
        line.starts_with("Próximo: ") && line.contains("vostok task detail validate QT-001")
    }));

    let mut names: Vec<String> = fs::read_dir(project.root().join(QUICK))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let expected = [
        "README.md",
        "criterios.md",
        "estado.yml",
        "execucao.md",
        "executivo.md",
        "registro.md",
        "tecnico.md",
        "verificacao.md",
    ];
    assert_eq!(names, expected);

    let state = show(&project, &format!("{QUICK}/estado.yml"));
    for line in [
        "id: QT-001",
        "kind: quick",
        "status: pending",
        "title: \"Corrigir rótulo\"",
    ] {
        assert_line(&state, line);
    }
    for key in ["spec:", "parent:", "wave:"] {
        assert!(!state.lines().any(|line| line.starts_with(key)), "{state}");
    }
    assert_line(&read(&project, SEQUENCES), "quick_tasks: 1");
}

#[test]
fn new_writes_request_and_done_when_in_readme() {
    let project = Project::new();
    let (code, _, stderr) = create(&project);
    assert_eq!(code, 0, "{stderr}");
    let readme = show(&project, &format!("{QUICK}/README.md"));
    let sections = concat!(
        "## Pedido\n\ntrocar o rótulo X\n\n",
        "## Pronto quando\n\n#{TASK_DONE_WHEN}\n\n## Arquivos\n"
    );
    assert_has(&readme, sections);
    assert_line(&readme, "- **Status:** pending");
    assert!(!readme.contains("**Spec:**"), "{readme}");
}

#[test]
fn state_change_keeps_request_and_done_when() {
    let project = Project::new();
    let request = "linha um\n\n## Detalhe\nlinha dois";
    let (code, _, stderr) = run(
        &project,
        &["task", "new", "Corrigir rótulo", "--request", request],
    );
    assert_eq!(code, 0, "{stderr}");
    let path = format!("{QUICK}/README.md");
    let filled = read(&project, &path).replace("#{TASK_DONE_WHEN}", "O rótulo mostra Y.");
    fs::write(project.root().join(&path), filled).unwrap();
    let (code, _, stderr) = run(&project, &["task", "adjust", "record-manual", "QT-001"]);
    assert_eq!(code, 0, "{stderr}");

    let (code, _, stderr) = run(
        &project,
        &["task", "set", "QT-001", "--titulo", "Outro título"],
    );
    assert_eq!(code, 0, "{stderr}");
    let readme = show(&project, &path);
    assert!(readme.starts_with("# QT-001: Outro título\n"), "{readme}");
    let sections = concat!(
        "## Pedido\n\nlinha um\n\n## Detalhe\nlinha dois\n\n",
        "## Pronto quando\n\nO rótulo mostra Y.\n\n## Arquivos\n"
    );
    assert_has(&readme, sections);
}

#[test]
fn new_without_the_key_continues_from_the_greatest_id() {
    let project = Project::new();
    drop_key(&project);
    make_dir(&project, "vostok/work/tasks/QT-004");
    assert_created(&project, "QT-005", "quick_tasks: 5");

    let archived = Project::new();
    drop_key(&archived);
    make_dir(&archived, "vostok/work/tasks/QT-004");
    make_dir(&archived, "vostok/work/.archive/QT-006");
    assert_created(&archived, "QT-007", "quick_tasks: 7");
}

#[test]
fn new_never_reuses_a_number() {
    let project = Project::new();
    assert_line(&read(&project, SEQUENCES), "quick_tasks: 0");
    make_dir(&project, "vostok/work/tasks/QT-002");
    assert_created(&project, "QT-003", "quick_tasks: 3");
    set_key(&project, Some("quick_tasks: 9"));
    assert_created(&project, "QT-010", "quick_tasks: 10");
}

#[test]
fn new_refuses_invalid_title_and_request() {
    let project = Project::new();
    let sequences = read(&project, SEQUENCES);
    let cases = [
        ("  ", "trocar", "O título não pode ser vazio"),
        ("Ok", "  ", "o pedido não pode ser vazio"),
        ("Ok", "#{X}", "o pedido não pode conter"),
        (
            "Ok",
            "a\n## Pronto quando\nb",
            "o pedido não pode ter a linha '## Pronto quando'",
        ),
    ];
    for (title, request, message) in cases {
        let (code, _, stderr) = run(&project, &["task", "new", title, "--request", request]);
        assert_eq!(code, 1, "{stderr}");
        assert_has(&stderr, message);
        assert_nothing_created(&project, &sequences);
    }
}

#[test]
fn new_without_the_quick_template_asks_for_update() {
    let project = Project::new();
    let sequences = read(&project, SEQUENCES);
    let template = "vostok/templates/task/quick-readme.md";
    fs::remove_file(project.root().join(template)).unwrap();
    let (code, _, stderr) = create(&project);
    assert_eq!(code, 1, "{stderr}");
    assert_has(&stderr, "template não encontrado: ");
    assert_has(&stderr, "quick-readme.md; rode: vostok update");
    assert_nothing_created(&project, &sequences);
    assert_line(&sequences, "quick_tasks: 0");
}

#[test]
fn new_help_shows_the_request_option() {
    let project = Project::new();
    let (code, stdout, stderr) = run(&project, &["task", "new", "--help"]);
    assert_eq!(code, 0, "{stderr}");
    assert_has(&stdout, "--request <PEDIDO>");
}
