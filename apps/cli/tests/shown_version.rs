//! Versão do conteúdo mostrado: cálculo, recusas e a ajuda dos testes que aprova com ela.

mod common;

use common::approval::version_in;
use vostok::commands::cycle::outcome::exit_status;
use vostok::commands::shown_version::{refusal, require, version_line, version_of};

const CURRENT: &str = "ba7816bf8f01";
const SHOW: &str = "vostok spec approve validate SPEC-001";

#[test]
fn version_is_the_first_12_hex_of_sha256() {
    assert_eq!(version_of(b"abc"), CURRENT);
    assert_eq!(version_of(b""), "e3b0c44298fc");
}

#[test]
fn version_repeats_for_same_content_and_changes_with_it() {
    let version = version_of("conteúdo".as_bytes());
    assert_eq!(version_of("conteúdo".as_bytes()), version);
    assert_ne!(version_of("conteúdo\n".as_bytes()), version);
    assert_eq!(version.len(), 12);
    assert!(version
        .chars()
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
}

#[test]
fn version_line_carries_the_label() {
    assert_eq!(version_line(CURRENT), "Versão: ba7816bf8f01");
}

#[test]
fn refusal_without_version_points_to_the_show_command() {
    let expected = "Parar: a aprovação precisa da versão mostrada ao usuário\n\
                    Próximo: vostok spec approve validate SPEC-001\n";
    assert_eq!(refusal(CURRENT, None, SHOW).as_deref(), Some(expected));
}

fn different_version_text(given: &str) -> String {
    format!(
        "Versão: ba7816bf8f01\n\
         Parar: a versão {given} não é a atual; o conteúdo mudou depois de mostrado\n\
         Próximo: mostrar de novo ao usuário e aprovar com --version ba7816bf8f01\n"
    )
}

#[test]
fn refusal_with_other_version_shows_the_current_one() {
    let text = refusal(CURRENT, Some("e3b0c44298fc"), SHOW);
    assert_eq!(text, Some(different_version_text("e3b0c44298fc")));
}

#[test]
fn refusal_with_malformed_version_shows_the_current_one() {
    for given in ["", "ba7816bf8f0", "ba7816bf8f01cf", "BA7816BF8F01"] {
        let text = refusal(CURRENT, Some(given), SHOW);
        assert_eq!(text, Some(different_version_text(given)), "{given:?}");
    }
}

#[test]
fn current_version_is_accepted() {
    assert_eq!(refusal(CURRENT, Some(CURRENT), SHOW), None);
    assert!(require(CURRENT, Some(CURRENT), SHOW).is_ok());
}

#[test]
fn refusal_exits_with_code_1() {
    for given in [None, Some("e3b0c44298fc")] {
        let error = require(CURRENT, given, SHOW).expect_err("deve recusar");
        assert_eq!(exit_status(&error), Some(1), "{given:?}");
    }
}

#[test]
fn helper_reads_the_last_shown_version() {
    let output = "Versão: e3b0c44298fc\ntexto\nVersão: ba7816bf8f01\nPróximo: aprovar\n";
    assert_eq!(version_in(output), CURRENT);
}

/// Spec: a versão é a do corpo da refinada, e o `spec approve approve` só aceita a atual.
mod spec_version {
    use std::fs;
    use std::path::{Path, PathBuf};

    use assert_cmd::assert::Assert;

    use super::common::approval::{approve_spec, shown_version};
    use super::common::Project;
    use vostok::commands::shown_version::{refusal, version_line, version_of};

    const ID: &str = "SPEC-001";
    const MARK: [&str; 3] = ["spec", "mark-refined", ID];
    const VALIDATE: [&str; 4] = ["spec", "approve", "validate", ID];
    const APPROVE: [&str; 4] = ["spec", "approve", "approve", ID];
    const RECORD: [&str; 5] = ["spec", "adjust", "record", ID, "Ajuste de teste"];
    const RECORD_IDS: [&str; 7] = ["spec", "adjust", "record", ID, "Ajuste", "--ids", "RF-01"];
    const SHOW: &str = "vostok spec approve validate SPEC-001";
    const REFINED: &str = "work/specs/refined/SPEC-001-exemplo.md";
    const DRAFT: &str = "work/specs/draft/SPEC-001-exemplo.md";
    const APPROVED: &str = "\nstatus: approved\n";
    const FILL: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fill-refined.py"
    );

    fn stdout_of(project: &Project, args: &[&str]) -> String {
        let output = project.vostok().args(args).assert().success();
        String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
    }

    /// Spec refinada e preenchida, com o rascunho ainda em `draft`; devolve a refinada.
    fn filled_spec(project: &Project) -> PathBuf {
        stdout_of(project, &["spec", "new", "Exemplo"]);
        stdout_of(project, &["spec", "refine", ID, "improvement"]);
        let file = project.harness().join(REFINED);
        let mut fill = std::process::Command::new("python3");
        assert!(fill.arg(FILL).arg(&file).status().unwrap().success());
        fs::write(project.root().join("AGENTS.md"), "").unwrap();
        file
    }

    /// Versão calculada pelo teste: o corpo depois do front-matter.
    fn body_version(file: &Path) -> String {
        let content = fs::read_to_string(file).unwrap();
        version_of(content.splitn(3, "---\n").nth(2).unwrap().as_bytes())
    }

    /// `spec approve approve` com os argumentos a mais (`--version <hash>` ou nenhum).
    fn approve_with(project: &Project, extra: &[&str]) -> Assert {
        project.vostok().args(APPROVE).args(extra).assert()
    }

    /// Stdout da aprovação recusada com o código 1.
    fn refused(project: &Project, extra: &[&str]) -> String {
        let output = approve_with(project, extra).code(1);
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }

    #[test]
    fn spec_commands_print_the_body_version_last() {
        let project = Project::new();
        let file = filled_spec(&project);
        let line = |stdout: String| stdout.lines().last().unwrap_or_default().to_string();
        let shown = version_line(&body_version(&file));
        assert_eq!(line(stdout_of(&project, &MARK)), shown);
        assert_eq!(line(stdout_of(&project, &VALIDATE)), shown);
        let detailed = ["spec", "approve", "validate", "--detalhe", ID];
        assert_eq!(line(stdout_of(&project, &detailed)), shown);
        let recorded = line(stdout_of(&project, &RECORD));
        assert_ne!(recorded, shown);
        assert_eq!(recorded, version_line(&body_version(&file)));
    }

    #[test]
    fn spec_approved_only_with_the_current_shown_version() {
        let project = Project::new();
        let file = filled_spec(&project);
        stdout_of(&project, &MARK);
        let old = shown_version(&project, &VALIDATE);
        stdout_of(&project, &RECORD);
        let before = fs::read_to_string(&file).unwrap();
        let expected = refusal(&body_version(&file), Some(&old), SHOW).unwrap();
        assert_eq!(refused(&project, &["--version", &old]), expected);
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
        approve_spec(&project, ID).success();
        assert!(fs::read_to_string(&file).unwrap().contains(APPROVED));
    }

    #[test]
    fn spec_approve_without_version_writes_nothing() {
        let project = Project::new();
        let file = filled_spec(&project);
        stdout_of(&project, &MARK);
        let before = fs::read_to_string(&file).unwrap();
        let expected = "Parar: a aprovação precisa da versão mostrada ao usuário\n\
                        Próximo: vostok spec approve validate SPEC-001\n";
        assert_eq!(refused(&project, &[]), expected);
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
        assert!(project.harness().join(DRAFT).exists());
    }

    #[test]
    fn spec_reapproval_also_requires_the_version() {
        let project = Project::new();
        let file = filled_spec(&project);
        stdout_of(&project, &MARK);
        approve_spec(&project, ID).success();
        let approved = fs::read_to_string(&file).unwrap();
        fs::write(&file, approved.replace(APPROVED, "\nstatus: planned\n")).unwrap();
        stdout_of(&project, &RECORD_IDS);
        let before = fs::read_to_string(&file).unwrap();
        assert!(before.contains("\nchanged_ids: [RF-01]\n"), "{before}");
        refused(&project, &[]);
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn spec_refined_before_this_version_is_approved_with_the_computed_one() {
        let project = Project::new();
        let file = filled_spec(&project);
        stdout_of(&project, &["spec", "adjust", "record-manual", ID]);
        approve_with(&project, &["--version", &body_version(&file)]).success();
        assert!(fs::read_to_string(&file).unwrap().contains(APPROVED));
    }
}

/// Plano: a versão é a do arquivo do plano, e as tarefas só são criadas com ela.
mod plan_version {
    use assert_cmd::assert::Assert;

    use super::common::approval::{approve_shown, shown_version};
    use super::common::detail_fixture::{profile_plan, run, score, spec_and_plan, SHORT_SPEC};
    use super::common::Project;
    use vostok::commands::shown_version::version_of;

    const PLAN: &str = "vostok/work/plans/SPEC-001.md";
    const TASKS: &str = "vostok/work/tasks/SPEC-001";
    const VALIDATE: [&str; 3] = ["plan", "validate", "SPEC-001"];
    const CREATE: [&str; 4] = ["plan", "approve", "create-tasks", "SPEC-001"];
    const RECORD: [&str; 5] = ["plan", "adjust", "record", "SPEC-001", "Resumo do ajuste"];
    const ROWS: &str = "| TASK-01 | Tarefa TASK-01 | Faz. | tarefa | desenvolvedor | - | - | RF-01, CT-01 |\n| TASK-02 | Tarefa TASK-02 | Faz. | tarefa | desenvolvedor | - | - | RF-02 |";
    const FACTS: &str =
        "| TASK-01 | 0 | 2 | sim | não | não |\n| TASK-02 | 0 | 2 | sim | não | não |";
    const HISTORY: &str =
        "\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";

    /// Spec aprovada com um plano pontuado de duas tarefas, com o histórico de ajustes.
    fn scored_plan() -> Project {
        let project = Project::new();
        let plan = format!("{}{HISTORY}", profile_plan(ROWS, FACTS));
        spec_and_plan(&project, "improvement", SHORT_SPEC, &plan);
        score(&project);
        project
    }

    fn plan_file_version(project: &Project) -> String {
        version_of(&std::fs::read(project.root().join(PLAN)).unwrap())
    }

    fn create_with(project: &Project, extra: &[&str]) -> Assert {
        project.vostok().args(CREATE).args(extra).assert()
    }

    fn stdout_of(assert: &Assert) -> String {
        String::from_utf8(assert.get_output().stdout.clone()).unwrap()
    }

    fn stderr_of(assert: &Assert) -> String {
        String::from_utf8(assert.get_output().stderr.clone()).unwrap()
    }

    fn task_created(project: &Project, id: &str) -> bool {
        project
            .root()
            .join(format!("{TASKS}/{id}/estado.yml"))
            .is_file()
    }

    #[test]
    fn validate_prints_the_version_of_the_plan_file() {
        let project = scored_plan();
        let (ok, stdout, stderr) = run(&project, &VALIDATE);
        assert!(ok, "{stderr}");
        assert!(stdout.starts_with("Plano de SPEC-001 válido: "), "{stdout}");
        let expected = format!("\nVersão: {}\n", plan_file_version(&project));
        assert!(stdout.ends_with(&expected), "{stdout}");
    }

    #[test]
    fn adjust_record_prints_the_version_of_the_recorded_file() {
        let project = scored_plan();
        let before = plan_file_version(&project);
        let (ok, stdout, stderr) = run(&project, &RECORD);
        assert!(ok, "{stderr}");
        let after = plan_file_version(&project);
        assert_ne!(after, before);
        assert!(
            stdout.starts_with("Ajuste 1 registrado no plano de SPEC-001: "),
            "{stdout}"
        );
        assert!(
            stdout.ends_with(&format!("\nVersão: {after}\n")),
            "{stdout}"
        );
    }

    #[test]
    fn create_tasks_with_the_shown_version_creates_the_tasks() {
        let project = scored_plan();
        let version = shown_version(&project, &VALIDATE);
        let created = create_with(&project, &["--version", &version]).success();
        let stdout = stdout_of(&created);
        assert!(
            stdout.starts_with("Tarefas de SPEC-001 criadas em "),
            "{stdout}"
        );
        assert!(task_created(&project, "TASK-01"));
        assert!(task_created(&project, "TASK-02"));
    }

    #[test]
    fn create_tasks_with_the_version_before_an_adjustment_is_refused() {
        let project = scored_plan();
        let old = shown_version(&project, &VALIDATE);
        let (ok, _, stderr) = run(&project, &RECORD);
        assert!(ok, "{stderr}");
        let current = plan_file_version(&project);
        let refused = create_with(&project, &["--version", &old]).code(1);
        let expected = format!(
            "Versão: {current}\n\
             Parar: a versão {old} não é a atual; o conteúdo mudou depois de mostrado\n\
             Próximo: mostrar de novo ao usuário e aprovar com --version {current}\n"
        );
        assert_eq!(stdout_of(&refused), expected);
        assert_eq!(stderr_of(&refused), "");
        assert!(!project.root().join(TASKS).exists());
    }

    #[test]
    fn create_tasks_without_version_is_refused_and_writes_nothing() {
        let project = scored_plan();
        let refused = create_with(&project, &[]).code(1);
        let expected = "Parar: a aprovação precisa da versão mostrada ao usuário\n\
                        Próximo: vostok plan validate SPEC-001\n";
        assert_eq!(stdout_of(&refused), expected);
        assert_eq!(stderr_of(&refused), "");
        assert!(!project.root().join(TASKS).exists());
    }

    #[test]
    fn refused_versions_do_not_count_the_create_tasks_turns() {
        let project = scored_plan();
        create_with(&project, &[]).code(1);
        create_with(&project, &["--version", "000000000000"]).code(1);
        let created = approve_shown(&project, &VALIDATE, &CREATE).success();
        let stdout = stdout_of(&created);
        assert!(
            stdout.starts_with("Tarefas de SPEC-001 criadas em "),
            "{stdout}"
        );
        assert!(!stdout.contains("## Voltas detectadas"), "{stdout}");
    }

    #[test]
    fn plan_without_new_fields_is_approved_with_its_content_version() {
        let project = scored_plan();
        let plan = std::fs::read_to_string(project.root().join(PLAN)).unwrap();
        assert!(!plan.contains("version"), "{plan}");
        let version = plan_file_version(&project);
        create_with(&project, &["--version", &version]).success();
        assert!(task_created(&project, "TASK-01"));
    }

    #[test]
    fn resumed_approval_keeps_the_existing_folder_refusal() {
        let project = scored_plan();
        let version = shown_version(&project, &VALIDATE);
        create_with(&project, &["--version", &version]).success();
        let cases: [&[&str]; 2] = [&[], &["--version", version.as_str()]];
        for extra in cases {
            let refused = create_with(&project, extra).code(1);
            assert_eq!(stdout_of(&refused), "", "{extra:?}");
            let stderr = stderr_of(&refused);
            assert!(
                stderr.starts_with("Erro: a pasta de tarefas de SPEC-001 já existe: "),
                "{extra:?}: {stderr}"
            );
        }
    }

    #[test]
    fn create_tasks_help_lists_the_version_option() {
        let project = Project::new();
        let help = project
            .vostok()
            .args(["plan", "approve", "create-tasks", "--help"])
            .assert()
            .success();
        let stdout = stdout_of(&help);
        assert!(stdout.contains("--version <VERSION>"), "{stdout}");
    }
}
