//! Aprova com a versão que o comando que mostra imprimiu.

use assert_cmd::assert::Assert;
use assert_cmd::Command;

use super::Project;

const VERSION_PREFIX: &str = "Versão: ";

/// Última linha `Versão: ` da saída.
pub fn version_in(output: &str) -> String {
    output
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(VERSION_PREFIX))
        .expect("a saída traz a linha da versão")
        .to_string()
}

/// Roda o comando que mostra, exigindo sucesso, e devolve a versão impressa.
pub fn shown_version(project: &Project, show: &[&str]) -> String {
    let output = project.vostok().args(show).assert().success();
    let stdout = output.get_output().stdout.clone();
    version_in(&String::from_utf8(stdout).expect("stdout em UTF-8"))
}

/// Roda `approve` com o `--version` impresso por `show`; quem chama confere o resultado.
pub fn approve_shown(project: &Project, show: &[&str], approve: &[&str]) -> Assert {
    let version = shown_version(project, show);
    project
        .vostok()
        .args(approve)
        .args(["--version", &version])
        .assert()
}

/// Aprova a spec com a versão impressa por `spec approve validate`.
pub fn approve_spec(project: &Project, id: &str) -> Assert {
    approve_shown(
        project,
        &["spec", "approve", "validate", id],
        &["spec", "approve", "approve", id],
    )
}

/// Comando `project approve` já com a versão que o `project validate` imprimiu.
pub fn approve_project(project: &Project, id: &str) -> Command {
    let version = shown_version(project, &["project", "validate", id]);
    let mut command = project.vostok();
    command.args(["project", "approve", id, "--version", &version]);
    command
}
