//! Regressão da tarefa nova: só bloqueia quando algo piora (SPEC-130).

mod common;

use common::advancing::{project_for, state_of, write_task_folder, BASE, TASK_DIR};
use common::detail_fixture::{run, write_file};
use common::task_format::set_format;
use common::Project;

const OUTPUT: &str = "saida.txt";
const BREAK: &str = "quebrou.txt";
const VERIFICATION: &str = "### Baseline\n\n- `cat saida.txt; test ! -f quebrou.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n";
const TWO_TESTS: &str = "test soma ... ok\ntest divide ... ok\n";
const NOTED: &str = "com diferença sem piora";

/// Tarefa em execução com o baseline coletado sobre a saída dada.
fn running(output: &str, lean: bool, broken: bool) -> Project {
    let project = project_for("[]");
    write_file(&project, "a.txt", "um\n");
    write_task_folder(
        &project,
        "TASK-01",
        &state_of("TASK-01", "in_progress"),
        &BASE,
    );
    set_format(&project, "SPEC-001/TASK-01", lean);
    write_file(
        &project,
        &format!("{TASK_DIR}/verificacao.md"),
        VERIFICATION,
    );
    write_file(&project, OUTPUT, output);
    if broken {
        write_file(&project, BREAK, "sim\n");
    }
    let (success, stdout, stderr) = run(&project, &["task", "baseline", "SPEC-001", "TASK-01"]);
    assert!(success, "{stdout}\n{stderr}");
    project
}

fn task_file(project: &Project, name: &str) -> String {
    std::fs::read_to_string(project.root().join(TASK_DIR).join(name)).unwrap()
}

fn regression(project: &Project) -> (bool, String) {
    let (success, stdout, stderr) = run(project, &["task", "regression", "SPEC-001", "TASK-01"]);
    println!("$ vostok task regression SPEC-001 TASK-01\n{stdout}{stderr}");
    (success, format!("{stdout}{stderr}"))
}

fn last_record(project: &Project) -> String {
    task_file(project, "registro.md")
        .lines()
        .rfind(|line| line.contains("| regressão |"))
        .unwrap()
        .to_string()
}

fn blocks(project: &Project, expected: &[&str]) -> String {
    let (success, shown) = regression(project);
    assert!(!success, "{shown}");
    for text in expected {
        assert!(shown.contains(text), "falta '{text}' em:\n{shown}");
    }
    assert!(task_file(project, "estado.yml").contains("status: blocked"));
    assert!(last_record(project).contains("| failed |"));
    shown
}

fn passes(project: &Project, expected: &[&str]) -> String {
    let (success, shown) = regression(project);
    assert!(success, "{shown}");
    assert!(task_file(project, "estado.yml").contains("status: validating"));
    let record = last_record(project);
    assert!(record.contains("| passed |"), "{record}");
    for text in expected {
        assert!(shown.contains(text), "falta '{text}' em:\n{shown}");
        assert!(record.contains(text), "falta '{text}' em:\n{record}");
    }
    shown
}

#[test]
fn regression_ct10_exit_code_from_zero_blocks() {
    let project = running(TWO_TESTS, true, false);
    write_file(&project, BREAK, "sim\n");
    blocks(
        &project,
        &[
            "código de saída: 0 -> 1",
            "[1] cat saida.txt; test ! -f quebrou.txt",
        ],
    );
}

#[test]
fn regression_ct10_failed_test_blocks() {
    let project = running(TWO_TESTS, true, false);
    write_file(
        &project,
        OUTPUT,
        "test soma ... FAILED\ntest divide ... ok\n",
    );
    let shown = blocks(&project, &["teste que falhou: soma"]);
    assert!(!shown.contains("divide"), "{shown}");
}

#[test]
fn regression_cb02_renamed_test_blocks_and_can_be_accepted() {
    let project = running(TWO_TESTS, true, false);
    write_file(&project, OUTPUT, "test adicao ... ok\ntest divide ... ok\n");
    blocks(&project, &["teste que sumiu: soma"]);
    let (success, stdout, stderr) = run(
        &project,
        &[
            "task",
            "resume",
            "SPEC-001",
            "TASK-01",
            "--accept-regression",
            "1",
            "renomeado",
        ],
    );
    assert!(success, "{stdout}\n{stderr}");
    passes(&project, &["1 aceito(s) pelo usuário"]);
}

#[test]
fn regression_ct11_new_reordered_shorter_and_warning_pass() {
    let base = "compilando\ntest soma ... ok\ntest divide ... ok\n";
    let scenes = [
        (format!("{base}test nova ... ok\n"), "1 teste(s) novo(s)"),
        (
            "compilando\ntest divide ... ok\ntest soma ... ok\n".to_string(),
            "mesmas linhas em outra ordem",
        ),
        (TWO_TESTS.to_string(), "1 linha(s) a menos"),
        (
            format!("{base}warning: variável sem uso\n"),
            "1 linha(s) nova(s)",
        ),
    ];
    for (output, summary) in scenes {
        let project = running(base, true, false);
        write_file(&project, OUTPUT, &output);
        passes(&project, &[NOTED, summary]);
    }
}

#[test]
fn regression_slow_test_warning_is_not_worse() {
    let after = "test nome ... ok\n";
    let own_line = "test nome has been running for over 60 seconds\ntest nome ... ok\n";
    let one_at_a_time = "test nome ... test nome has been running for over 60 seconds\nok\n";
    for before in [own_line, one_at_a_time] {
        let project = running(before, true, false);
        write_file(&project, OUTPUT, after);
        passes(&project, &[NOTED]);
    }
}

#[test]
fn regression_ignored_test_is_recorded() {
    let project = running(TWO_TESTS, true, false);
    write_file(
        &project,
        OUTPUT,
        "test soma ... ignored\ntest divide ... ok\n",
    );
    passes(&project, &[NOTED, "agora pulado(s): soma"]);
}

#[test]
fn regression_cb01_only_passing_tests_count() {
    let base = "test soma ... ok\ntest divide ... FAILED\n";
    let project = running(base, true, true);
    write_file(&project, OUTPUT, &format!("{base}fim\n"));
    passes(&project, &[NOTED, "1 linha(s) nova(s)"]);
    write_file(
        &project,
        OUTPUT,
        "test soma ... FAILED\ntest divide ... FAILED\n",
    );
    let shown = blocks(&project, &["teste que falhou: soma"]);
    assert!(!shown.contains("divide"), "{shown}");
}

#[test]
fn regression_cb03_output_without_tests_follows_the_exit_code() {
    let project = running("versão um\n", true, false);
    write_file(&project, OUTPUT, "versão dois\n");
    passes(&project, &[NOTED, "1 linha(s) nova(s), 1 linha(s) a menos"]);
    write_file(&project, BREAK, "sim\n");
    blocks(&project, &["código de saída: 0 -> 1"]);
}

#[test]
fn regression_cb12_legacy_task_still_blocks_on_any_difference() {
    let project = running("compilando\ntest soma ... ok\n", false, false);
    write_file(&project, OUTPUT, "test soma ... ok\ntest nova ... ok\n");
    let shown = blocks(&project, &["Comandos com resultado diferente do baseline"]);
    assert!(!shown.contains(NOTED), "{shown}");
}
