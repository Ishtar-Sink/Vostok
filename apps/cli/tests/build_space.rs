//! Espaço das pastas de build (SPEC-099).

mod common;

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use common::Project;
use tempfile::TempDir;

const MIB: u64 = 1024 * 1024;

fn write(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Arquivo esparso: tem o tamanho pedido sem ocupar disco.
fn sized(project_dir: &Path, relative: &str, bytes: u64) {
    let path = project_dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    File::create(path).unwrap().set_len(bytes).unwrap();
}

fn set_build_space(project: &Project, yaml: &str) {
    let path = project.harness().join("config/tasks.yml");
    let content = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = content.lines().collect();
    let mut out = String::new();
    match lines.iter().position(|line| *line == "build_space:") {
        Some(start) => {
            let mut end = start + 1;
            while end < lines.len() {
                let line = lines[end];
                let indented = line.starts_with(' ') || line.starts_with('\t');
                if indented || line.trim().is_empty() || line.trim_start().starts_with('#') {
                    end += 1;
                } else {
                    break;
                }
            }
            for line in &lines[..start] {
                out.push_str(line);
                out.push('\n');
            }
            out.push_str(yaml);
            if !yaml.ends_with('\n') {
                out.push('\n');
            }
            for line in &lines[end..] {
                out.push_str(line);
                out.push('\n');
            }
        }
        None => {
            out.push_str(&content);
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(yaml);
        }
    }
    fs::write(path, out).unwrap();
}

fn space(project: &Project) -> (i32, String) {
    let output = project
        .vostok()
        .args(["build", "space"])
        .output()
        .expect("rodar vostok build space");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(args)
        .current_dir(dir)
        .status()
        .expect("rodar git");
    assert!(status.success(), "git {args:?} falhou");
}

fn project_in(parent: &TempDir) -> Project {
    let dir = TempDir::new_in(parent.path()).unwrap();
    vostok::embedded::extract_to(&dir.path().join("vostok")).unwrap();
    Project { dir }
}

#[test]
fn space_detects_target_next_to_cargo_toml_with_default_limit() {
    let project = Project::new();
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/debug/a.bin", 3 * MIB);
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| app/target | 3.0 MB | não |"), "{out}");
    assert!(out.contains("Total: 3.0 MB de 20 GB."), "{out}");
}

#[test]
fn space_without_build_dirs_lists_nothing() {
    let project = Project::new();
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Nenhuma pasta de build."), "{out}");
    assert!(out.contains("Total: 0 B de 20 GB."), "{out}");
}

#[test]
fn space_configured_dirs_are_listed_with_their_size() {
    let project = Project::new();
    set_build_space(
        &project,
        "build_space:\n  limit_gb: 20\n  dirs:\n    - path: out/a\n      clean: rm -rf out/a\n    - path: out/b\n      clean: rm -rf out/b\n",
    );
    sized(project.root(), "out/a/x", 2 * MIB);
    sized(project.root(), "out/b/y", MIB);
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/z", MIB);
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| out/a | 2.0 MB | não |"), "{out}");
    assert!(out.contains("| out/b | 1.0 MB | não |"), "{out}");
    assert!(!out.contains("app/target"), "{out}");
}

#[test]
fn space_missing_configured_dir_counts_as_zero() {
    let project = Project::new();
    set_build_space(
        &project,
        "build_space:\n  limit_gb: 20\n  dirs:\n    - path: out/nao-existe\n      clean: rm -rf out/nao-existe\n",
    );
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| out/nao-existe | 0 B | não |"), "{out}");
}

#[test]
fn space_over_the_limit_exits_1() {
    let project = Project::new();
    set_build_space(&project, "build_space:\n  limit_gb: 0\n  dirs: []\n");
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/x", MIB);
    let (code, out) = space(&project);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("Acima do limite: limpe com vostok build clean --maiores"),
        "{out}"
    );
    assert!(out.contains("de 0 GB."), "{out}");
}

#[test]
fn space_sums_worktrees_and_ignores_prunable() {
    let parent = TempDir::new().unwrap();
    let project = project_in(&parent);
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    git(project.root(), &["init", "-q"]);
    git(project.root(), &["add", "-A"]);
    git(project.root(), &["commit", "-qm", "base"]);
    sized(project.root(), "app/target/x", MIB);
    let ok = parent.path().join("wt-ok");
    let gone = parent.path().join("wt-gone");
    git(
        project.root(),
        &["worktree", "add", "-q", ok.to_str().unwrap()],
    );
    git(
        project.root(),
        &[
            "worktree",
            "add",
            "-q",
            gone.to_str().unwrap(),
            "-b",
            "gone",
        ],
    );
    sized(&ok, "app/target/x", 2 * MIB);
    fs::remove_dir_all(&gone).unwrap();
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| app/target | 1.0 MB |"), "{out}");
    assert!(
        out.lines()
            .any(|line| line.contains("wt-ok/app/target") && line.contains("2.0 MB")),
        "{out}"
    );
    assert!(!out.contains("wt-gone"), "{out}");
    assert!(out.contains("Total: 3.0 MB de 20 GB."), "{out}");
}

#[test]
fn space_outside_git_measures_only_the_checkout() {
    let project = Project::new();
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/x", MIB);
    let (code, out) = space(&project);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.matches("target").count(), 1, "{out}");
    assert!(out.contains("Total: 1.0 MB de 20 GB."), "{out}");
}

#[test]
fn space_marks_the_checkout_with_a_running_task() {
    let project = Project::new();
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/x", MIB);
    let estado = "vostok/work/tasks/SPEC-001/TASK-01/estado.yml";
    write(&project, estado, "status: in_progress\n");
    let (_, out) = space(&project);
    assert!(out.contains("| app/target | 1.0 MB | sim |"), "{out}");
    write(&project, estado, "status: done\n");
    let (_, out) = space(&project);
    assert!(out.contains("| app/target | 1.0 MB | não |"), "{out}");
}

#[test]
fn space_measures_thousands_of_files_quickly() {
    let project = Project::new();
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    for index in 0..2000 {
        sized(
            project.root(),
            &format!("app/target/deps/f{index}.bin"),
            MIB * 5 / 2,
        );
    }
    let started = Instant::now();
    let (code, out) = space(&project);
    let elapsed = started.elapsed();
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("4.9 GB"), "{out}");
    assert!(elapsed.as_secs_f64() < 2.0, "demorou {elapsed:?}");
}
