//! Testes de integração de `spec new --issue` e `spec list --issue`.

mod common;

use std::fs;

use common::Project;

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn archive_spec(project: &Project, id: &str, issue: u64) {
    let folder = project.harness().join("work/.archive").join(id);
    fs::create_dir_all(&folder).unwrap();
    let content =
        format!("---\nid: {id}\ntitle: \"antiga\"\nstatus: archived\nissue: {issue}\n---\n");
    fs::write(folder.join("spec.md"), content).unwrap();
}

fn project_with_archived_specs() -> Project {
    let project = Project::new();
    archive_spec(&project, "SPEC-900", 36);
    archive_spec(&project, "SPEC-901", 7);
    project
}

fn only_file_in(project: &Project, folder: &str) -> String {
    let mut entries = fs::read_dir(project.harness().join(folder)).unwrap();
    let file = entries.next().expect("um arquivo na pasta").unwrap().path();
    fs::read_to_string(file).unwrap()
}

#[test]
fn new_with_issue_writes_the_front_matter() {
    let project = Project::new();
    let stdout = stdout_of(project.vostok().args(["spec", "new", "x", "--issue", "36"]));

    let draft = only_file_in(&project, "work/specs/draft");
    assert!(draft.contains("tags: []\nissue: 36\n---\n"), "{draft}");
    assert!(stdout.contains("SPEC-001 criada em "), "{stdout}");
    assert!(
        stdout.ends_with(
            "Próximo: refinar pela skill refine-spec, com `vostok spec refine SPEC-001 <tipo>`\n"
        ),
        "{stdout}"
    );
}

#[test]
fn list_by_issue_includes_archived_specs() {
    let project = project_with_archived_specs();
    stdout_of(project.vostok().args(["spec", "new", "x", "--issue", "36"]));
    stdout_of(project.vostok().args(["spec", "new", "outra"]));

    let stdout = stdout_of(project.vostok().args(["spec", "list", "--issue", "36"]));

    assert!(stdout.contains("| SPEC-001 | x | draft |"), "{stdout}");
    assert!(
        stdout.contains("| SPEC-900 | antiga | archived |"),
        "{stdout}"
    );
    assert!(!stdout.contains("outra |"), "{stdout}");
    assert!(!stdout.contains("SPEC-901"), "{stdout}");
    assert!(
        stdout.ends_with(
            "Próximo: usar a spec SPEC-001, SPEC-900 e não criar outra para a issue 36\n"
        ),
        "{stdout}"
    );
}

#[test]
fn list_by_issue_without_specs_is_empty() {
    let project = project_with_archived_specs();
    let stdout = stdout_of(project.vostok().args(["spec", "list", "--issue", "99"]));
    assert_eq!(
        stdout,
        "Nenhuma spec encontrada.\nPróximo: vostok spec new \"<título>\" --issue 99\n"
    );
}

#[test]
fn list_by_issue_respects_the_status_filter() {
    let project = project_with_archived_specs();
    stdout_of(project.vostok().args(["spec", "new", "x", "--issue", "36"]));

    let stdout = stdout_of(
        project
            .vostok()
            .args(["spec", "list", "archived", "--issue", "36"]),
    );

    assert!(stdout.contains("SPEC-900"), "{stdout}");
    assert!(!stdout.contains("SPEC-001"), "{stdout}");
}

#[test]
fn refined_spec_keeps_the_issue() {
    let project = Project::new();
    stdout_of(project.vostok().args(["spec", "new", "x", "--issue", "36"]));
    stdout_of(
        project
            .vostok()
            .args(["spec", "refine", "SPEC-001", "study"]),
    );

    let refined = only_file_in(&project, "work/specs/refined");
    assert!(refined.contains("\nissue: 36\n"), "{refined}");
}
