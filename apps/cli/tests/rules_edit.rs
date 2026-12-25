mod common;

use std::fs;

use common::Project;

const CATEGORY: &str = "vostok/rules/project/code-style.md";
const ORIGINAL: &str = "# Estilo de código\n\nDefine o estilo.\n\n[project/code-style-01]: Um.\n[project/code-style-02]: Removida em 2026-01-01.\n";

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn project() -> Project {
    let project = Project::new();
    let path = project.root().join(CATEGORY);
    fs::create_dir_all(path.parent().expect("pasta")).expect("criar pasta");
    fs::write(path, ORIGINAL).expect("gravar categoria");
    project
}

fn rules(project: &Project, args: &[&str]) -> Run {
    finish(project.vostok().arg("rules").args(args))
}

fn finish(command: &mut assert_cmd::Command) -> Run {
    let output = command.output().expect("executar o vostok");
    Run {
        code: output.status.code().expect("código de saída"),
        stdout: String::from_utf8(output.stdout).expect("stdout em UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("stderr em UTF-8"),
    }
}

fn category(project: &Project) -> String {
    fs::read_to_string(project.root().join(CATEGORY)).expect("ler categoria")
}

fn assert_success(run: &Run, message: &str) {
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        format!("{message}\nPróximo: vostok rules validate\n")
    );
    assert_eq!(run.stderr, "");
}

fn assert_refusal(run: &Run, next: &str, error: &str) {
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, format!("Próximo: {next}\n"));
    assert!(run.stderr.contains(error), "{}", run.stderr);
}

#[test]
fn ct04_add_appends_the_rule_after_the_removed_id() {
    let project = project();

    let run = rules(&project, &["add", "code-style", "Texto."]);

    assert_success(
        &run,
        "Regra project/code-style-03 gravada em rules/project/code-style.md",
    );
    assert_eq!(
        category(&project),
        format!("{ORIGINAL}[project/code-style-03]: Texto.\n")
    );
}

#[test]
fn add_writes_the_first_rule_after_one_blank_line() {
    let project = project();
    let created = rules(&project, &["create-category", "nova", "Nova", "Propósito."]);
    assert_eq!(created.code, 0, "{}", created.stderr);

    let run = rules(&project, &["add", "nova", "Texto."]);

    assert_success(
        &run,
        "Regra project/nova-01 gravada em rules/project/nova.md",
    );
    let content = fs::read_to_string(project.harness().join("rules/project/nova.md"))
        .expect("ler categoria nova");
    assert_eq!(
        content,
        "# Nova\n\nPropósito.\n\n[project/nova-01]: Texto.\n"
    );
}

#[test]
fn ct05_edit_keeps_the_id_and_refuses_a_removed_rule() {
    let project = project();
    let edited = ORIGINAL.replace("01]: Um.", "01]: Um novo.");

    let run = rules(&project, &["edit", "code-style", "1", "Um novo."]);

    assert_success(
        &run,
        "Regra project/code-style-01 alterada em rules/project/code-style.md",
    );
    assert_eq!(category(&project), edited);

    let refused = rules(&project, &["edit", "code-style", "02", "x"]);

    assert_refusal(
        &refused,
        "vostok rules add code-style \"<texto>\"",
        "a regra [project/code-style-02] foi removida; o ID não volta",
    );
    assert_eq!(category(&project), edited);
}

#[test]
fn edit_refuses_an_unknown_rule_and_a_bad_number() {
    let project = project();

    let unknown = rules(&project, &["edit", "code-style", "09", "x"]);

    assert_refusal(
        &unknown,
        "conferir o número em rules/project/code-style.md",
        "a regra [project/code-style-09] não existe em rules/project/code-style.md",
    );

    let bad = rules(&project, &["edit", "code-style", "abc", "x"]);

    assert_refusal(
        &bad,
        "vostok rules edit <categoria> <NN> \"<texto>\"",
        "número de regra inválido 'abc': use 1 ou 2 dígitos (ex.: 03)",
    );
    assert_eq!(category(&project), ORIGINAL);
}

#[test]
fn add_and_edit_refuse_an_empty_or_multiline_text() {
    let project = project();
    let add_next = "vostok rules add <categoria> \"<texto>\"";
    let edit_next = "vostok rules edit <categoria> <NN> \"<texto>\"";
    let cases = [
        ("code-style", "   ", "o texto da regra está vazio"),
        (
            "code-style",
            "a\nb",
            "o texto da regra deve ter uma linha só",
        ),
        ("Code_Style", "x", "use kebab-case"),
    ];

    for (name, text, error) in cases {
        let add = rules(&project, &["add", name, text]);
        assert_refusal(&add, add_next, error);
        let edit = rules(&project, &["edit", name, "01", text]);
        assert_refusal(&edit, edit_next, error);
    }
    assert_eq!(category(&project), ORIGINAL);
}

#[test]
fn ct06_add_in_an_unknown_category_points_to_create_category() {
    let project = project();

    let run = rules(&project, &["add", "nova", "Texto."]);

    assert_eq!(run.code, 3, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "Parar: a categoria 'nova' não existe\nPróximo: vostok rules create-category nova \"<título>\" \"<propósito>\"\n"
    );
    assert_eq!(run.stderr, "");
    assert!(!project.harness().join("rules/project/nova.md").exists());
    assert_eq!(category(&project), ORIGINAL);
}

#[test]
fn ct20_add_and_edit_run_with_an_empty_path() {
    let project = project();
    let offline = |args: &[&str]| finish(project.vostok().env("PATH", "").arg("rules").args(args));

    let add = offline(&["add", "code-style", "Três."]);
    let edit = offline(&["edit", "code-style", "01", "Um novo."]);

    assert_success(
        &add,
        "Regra project/code-style-03 gravada em rules/project/code-style.md",
    );
    assert_success(
        &edit,
        "Regra project/code-style-01 alterada em rules/project/code-style.md",
    );
    let expected = ORIGINAL.replace("01]: Um.", "01]: Um novo.");
    assert_eq!(
        category(&project),
        format!("{expected}[project/code-style-03]: Três.\n")
    );
}
