//! Testes do hook Stop que avisa dos commits sem liberação (SPEC-103 RF-27, RNF-05, CB-16).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{vostok_at, Project};

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "git {args:?}");
}

fn short_head(root: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn commit_file(root: &Path, name: &str, subject: &str) {
    fs::write(root.join(name), format!("{name}\n")).unwrap();
    git(root, &["add", name]);
    git(root, &["commit", "-q", "-m", subject]);
}

fn git_project() -> Project {
    let project = Project::new();
    git(project.root(), &["init", "-q", "-b", "main"]);
    project
}

fn release(project: &Project) {
    project
        .vostok()
        .args(["commit", "check"])
        .assert()
        .success();
}

fn stop(dir: &Path) -> String {
    let output = vostok_at(dir).args(["hook", "stop"]).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap()
}

fn warning(stdout: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(stdout).unwrap();
    assert!(value.get("decision").is_none(), "{stdout}");
    value["systemMessage"].as_str().unwrap().to_string()
}

#[test]
fn hook_stop_warns_about_new_commits() {
    let project = git_project();
    let root = project.root();
    release(&project);
    commit_file(root, "a.txt", "feat: novo");
    assert_eq!(
        warning(&stop(root)),
        format!(
            "Aviso: commits sem liberação: {} feat: novo. Use a skill approve-commit.",
            short_head(root)
        )
    );
}

#[test]
fn hook_stop_warns_about_removed_commits() {
    let project = git_project();
    let root = project.root();
    commit_file(root, "base.txt", "feat: base");
    commit_file(root, "b.txt", "feat: sai");
    let short = short_head(root);
    release(&project);
    git(root, &["reset", "-q", "--hard", "HEAD~1"]);
    assert_eq!(
        warning(&stop(root)),
        format!("Aviso: commits sem liberação: {short} feat: sai (removido). Use a skill approve-commit.")
    );
}

#[test]
fn hook_stop_is_silent_when_everything_is_released() {
    let project = git_project();
    commit_file(project.root(), "base.txt", "feat: base");
    release(&project);
    assert_eq!(stop(project.root()), "");
}

#[test]
fn hook_stop_is_silent_in_an_empty_folder() {
    let dir = tempfile::TempDir::new().unwrap();
    assert_eq!(stop(dir.path()), "");
}

#[test]
fn hook_stop_is_silent_without_git() {
    let project = Project::new();
    assert_eq!(stop(project.root()), "");
}

#[test]
fn hook_stop_does_not_create_the_reference() {
    let project = git_project();
    commit_file(project.root(), "a.txt", "feat: a");
    assert_eq!(stop(project.root()), "");
    assert!(!project.harness().join(".state/commit-ack").exists());
}

#[test]
fn hook_stop_is_silent_with_an_invalid_reference() {
    let project = git_project();
    release(&project);
    fs::write(project.harness().join(".state/commit-ack"), "lixo\n").unwrap();
    commit_file(project.root(), "a.txt", "feat: a");
    assert_eq!(stop(project.root()), "");
}
