//! Versão da identidade dos documentos: o `documents brand --preview` a imprime, e o
//! `documents brand` só grava com a atual.

mod common;

use std::fs;

use common::approval::{shown_version, version_in};
use common::Project;

const ICON: &str = "<svg/>";

fn config(project: &Project) -> String {
    fs::read_to_string(project.harness().join("config/documents.yml")).expect("ler documents.yml")
}

fn project_with_icon() -> Project {
    let project = Project::new();
    fs::write(project.root().join("logo.svg"), ICON).expect("gravar o ícone");
    project
}

fn stdout_of(project: &Project, args: &[&str]) -> String {
    let output = project.vostok().args(args).assert().success();
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

fn preview_args<'a>(args: &[&'a str]) -> Vec<&'a str> {
    [&["documents", "brand", "--preview"], args].concat()
}

fn preview_version(project: &Project, args: &[&str]) -> String {
    shown_version(project, &preview_args(args))
}

fn write(project: &Project, args: &[&str], version: &str) -> String {
    let command = [&["documents", "brand"], args, &["--version", version]].concat();
    stdout_of(project, &command)
}

/// Recusa do `documents brand`: código 1, sem saída de erro; devolve a saída padrão.
fn refused(project: &Project, args: &[&str], extra: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["documents", "brand"])
        .args(args)
        .args(extra)
        .assert()
        .code(1)
        .stderr("");
    String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8")
}

fn changed_text(shown: &str, current: &str) -> String {
    format!(
        "Versão: {current}\n\
         Parar: a versão {shown} não é a atual; o conteúdo mudou depois de mostrado\n\
         Próximo: mostrar de novo ao usuário e aprovar com --version {current}\n"
    )
}

#[test]
fn preview_shows_colors_name_icon_and_version_without_writing() {
    let project = project_with_icon();
    let before = config(&project);
    let args = [
        "--primary",
        "#336699",
        "--name",
        "Atria",
        "--icon",
        "logo.svg",
    ];
    let shown = stdout_of(&project, &preview_args(&args));
    assert!(
        shown.contains("light.brand_from: #7c3aed -> #336699\n"),
        "{shown}"
    );
    let version = version_in(&shown);
    assert_eq!(version.len(), 12);
    assert!(
        shown.ends_with(&format!(
            "Cor principal: #336699\n\
             Cor secundária: derivada da principal\n\
             Nome: Atria\n\
             Ícone: logo.svg\n\
             Versão: {version}\n"
        )),
        "{shown}"
    );
    assert_eq!(config(&project), before);
}

#[test]
fn preview_version_follows_the_content_and_not_the_folder() {
    let (first, second) = (project_with_icon(), project_with_icon());
    let args = ["--primary", "#336699", "--icon", "logo.svg"];
    let version = preview_version(&first, &args);
    assert_eq!(preview_version(&second, &args), version);
    for other in [
        &["--primary", "#336698", "--icon", "logo.svg"][..],
        &["--primary", "#336699", "--icon", "logo.svg", "--name", "A"],
        &["--primary", "#336699"],
    ] {
        assert_ne!(preview_version(&first, other), version, "{other:?}");
    }
}

#[test]
fn write_with_the_shown_version_records_the_identity() {
    let project = project_with_icon();
    let args = ["--primary", "#336699", "--icon", "logo.svg"];
    let version = preview_version(&project, &args);
    let out = write(&project, &args, &version);
    assert!(
        out.ends_with("Identidade gravada em vostok/config/documents.yml\n"),
        "{out}"
    );
    let written = config(&project);
    assert!(written.contains("primary: \"#336699\""), "{written}");
    assert!(written.contains("icon: \"logo.svg\""), "{written}");
}

#[test]
fn write_without_version_is_refused_and_writes_nothing() {
    let project = project_with_icon();
    let before = config(&project);
    let cases: [(&[&str], &str); 3] = [
        (&["--primary", "#336699"], "--primary '#336699'"),
        (&["--name", "Atria Docs"], "--name 'Atria Docs'"),
        (&["--icon", "logo.svg"], "--icon 'logo.svg'"),
    ];
    for (args, shown) in cases {
        assert_eq!(
            refused(&project, args, &[]),
            format!(
                "Parar: a aprovação precisa da versão mostrada ao usuário\n\
                 Próximo: vostok documents brand --preview {shown}\n"
            )
        );
        assert_eq!(config(&project), before);
    }
}

#[test]
fn write_is_refused_after_the_icon_changed() {
    let project = project_with_icon();
    let args = ["--primary", "#336699", "--icon", "logo.svg"];
    let shown = preview_version(&project, &args);
    let before = config(&project);
    fs::write(project.root().join("logo.svg"), "<svg id=\"b\"/>").expect("trocar o ícone");
    let current = preview_version(&project, &args);
    assert_eq!(
        refused(&project, &args, &["--version", &shown]),
        changed_text(&shown, &current)
    );
    assert_eq!(config(&project), before);
}

#[test]
fn write_is_refused_after_the_recorded_icon_changed() {
    let project = project_with_icon();
    let icon = ["--icon", "logo.svg"];
    write(&project, &icon, &preview_version(&project, &icon));
    let args = ["--primary", "#336699"];
    let shown = preview_version(&project, &args);
    let before = config(&project);
    fs::remove_file(project.root().join("logo.svg")).expect("apagar o ícone");
    let current = preview_version(&project, &args);
    assert_eq!(
        refused(&project, &args, &["--version", &shown]),
        changed_text(&shown, &current)
    );
    assert_eq!(config(&project), before);
}

#[test]
fn write_is_refused_after_the_config_changed() {
    let project = Project::new();
    let args = ["--primary", "#336699"];
    let shown = preview_version(&project, &args);
    let edited = format!("{}# nota\n", config(&project));
    fs::write(project.harness().join("config/documents.yml"), &edited).expect("editar");
    let current = preview_version(&project, &args);
    assert_eq!(
        refused(&project, &args, &["--version", &shown]),
        changed_text(&shown, &current)
    );
    assert_eq!(config(&project), edited);
}

#[test]
fn reset_needs_no_version_and_refuses_one() {
    let project = Project::new();
    let original = config(&project);
    let args = ["--primary", "#336699"];
    write(&project, &args, &preview_version(&project, &args));
    for conflict in [
        &["--reset", "--version", "abc"][..],
        &["--reset", "--preview"],
        &["--preview", "--primary", "#336699", "--version", "abc"],
    ] {
        let output = project
            .vostok()
            .args(["documents", "brand"])
            .args(conflict)
            .assert()
            .code(2);
        let stderr = String::from_utf8_lossy(&output.get_output().stderr).into_owned();
        assert!(stderr.contains("cannot be used with"), "{stderr}");
    }
    stdout_of(&project, &["documents", "brand", "--reset"]);
    assert_eq!(config(&project), original);
}

#[test]
fn brand_help_lists_preview_and_version() {
    let help = stdout_of(&Project::new(), &["documents", "brand", "--help"]);
    assert!(help.contains("--preview"), "{help}");
    assert!(help.contains("--version <VERSION>"), "{help}");
}
