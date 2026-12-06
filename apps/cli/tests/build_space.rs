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

const GIB: u64 = 1024 * MIB;

fn clean(project: &Project, flag: &str) -> (i32, String) {
    let mut command = project.vostok();
    command
        .args(["build", "clean"])
        .env_remove("CARGO_TARGET_DIR");
    if !flag.is_empty() {
        command.args(flag.split(' '));
    }
    let output = command.output().expect("rodar vostok build clean");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn three_dirs_with(project: &Project, limit: u32, media_clean: &str) {
    set_build_space(
        project,
        &format!(
            "build_space:\n  limit_gb: {limit}\n  dirs:\n    - path: out/grande\n      clean: rm -rf out/grande\n    - path: out/media\n      clean: {media_clean}\n    - path: out/pequena\n      clean: rm -rf out/pequena\n"
        ),
    );
    sized(project.root(), "out/grande/x", 3 * GIB);
    sized(project.root(), "out/media/x", 2 * GIB);
    sized(project.root(), "out/pequena/x", GIB);
    write(project, "out/manter.txt", "manter\n");
}

fn three_dirs(project: &Project, limit: u32) {
    three_dirs_with(project, limit, "rm -rf out/media");
}

/// Projeto num repositório git com uma worktree em `<parent>/wt`, com a pasta de config do harness.
fn project_with_worktree(parent: &TempDir) -> (Project, std::path::PathBuf) {
    let project = project_in(parent);
    write(&project, "README.md", "base\n");
    git(project.root(), &["init", "-q"]);
    git(project.root(), &["add", "-A"]);
    git(project.root(), &["commit", "-qm", "base"]);
    let worktree = parent.path().join("wt");
    git(
        project.root(),
        &["worktree", "add", "-q", worktree.to_str().unwrap()],
    );
    let config = worktree.join("vostok/config");
    if !config.is_dir() {
        copy_dir(&project.harness().join("config"), &config);
    }
    (project, worktree)
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn mark_running(checkout: &Path) {
    let estado = checkout.join("vostok/work/tasks/SPEC-001/TASK-01/estado.yml");
    fs::create_dir_all(estado.parent().unwrap()).unwrap();
    fs::write(estado, "status: in_progress\n").unwrap();
}

#[test]
fn clean_largest_first_stops_below_the_limit() {
    let project = Project::new();
    three_dirs(&project, 4);
    let (code, out) = clean(&project, "--maiores");
    assert_eq!(code, 0, "{out}");
    assert!(!project.root().join("out/grande").exists(), "{out}");
    assert!(project.root().join("out/media/x").exists(), "{out}");
    assert!(project.root().join("out/pequena/x").exists(), "{out}");
    assert!(out.contains("Limpa: out/grande: 3.0 GB liberados"), "{out}");
    assert!(
        out.contains("Liberado: 3.0 GB no total. Total agora: 3.0 GB de 4 GB."),
        "{out}"
    );
    assert!(!out.contains("Continua acima do limite"), "{out}");
}

#[test]
fn clean_largest_first_skips_the_running_checkout() {
    let parent = TempDir::new().unwrap();
    let (project, worktree) = project_with_worktree(&parent);
    three_dirs(&project, 4);
    sized(&worktree, "out/grande/x", 5 * GIB);
    mark_running(&worktree);
    let (code, out) = clean(&project, "--maiores");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.lines()
            .any(|line| line.starts_with("Pulada (em execução):")
                && line.contains("wt/out/grande")),
        "{out}"
    );
    let cleaned: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("Limpa:"))
        .collect();
    assert_eq!(
        cleaned,
        [
            "Limpa: out/grande: 3.0 GB liberados",
            "Limpa: out/media: 2.0 GB liberados",
            "Limpa: out/pequena: 1.0 GB liberados",
        ],
        "{out}"
    );
    assert!(worktree.join("out/grande/x").exists(), "{out}");
}

#[test]
fn clean_largest_first_with_everything_running_cleans_nothing() {
    let parent = TempDir::new().unwrap();
    let (project, worktree) = project_with_worktree(&parent);
    set_build_space(
        &project,
        "build_space:\n  limit_gb: 4\n  dirs:\n    - path: out/grande\n      clean: rm -rf out/grande\n",
    );
    sized(&worktree, "out/grande/x", 5 * GIB);
    mark_running(&worktree);
    let (code, out) = clean(&project, "--maiores");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("Limpa:"), "{out}");
    assert!(worktree.join("out/grande/x").exists(), "{out}");
    assert!(
        out.contains("Continua acima do limite: as pastas restantes estão em execução."),
        "{out}"
    );
}

#[test]
fn clean_all_cleans_every_listed_dir() {
    let project = Project::new();
    three_dirs(&project, 4);
    let (code, out) = clean(&project, "--todas");
    assert_eq!(code, 0, "{out}");
    for name in ["grande", "media", "pequena"] {
        assert!(!project.root().join("out").join(name).exists(), "{out}");
    }
    assert!(out.contains("Liberado: 6.0 GB no total."), "{out}");
}

#[test]
fn clean_current_cleans_only_this_checkout() {
    let parent = TempDir::new().unwrap();
    let (project, worktree) = project_with_worktree(&parent);
    three_dirs(&project, 4);
    sized(&worktree, "out/grande/x", GIB);
    let (code, out) = clean(&project, "--atual");
    assert_eq!(code, 0, "{out}");
    for name in ["grande", "media", "pequena"] {
        assert!(!project.root().join("out").join(name).exists(), "{out}");
    }
    assert!(worktree.join("out/grande/x").exists(), "{out}");
    assert!(!out.contains("wt/out/grande"), "{out}");
}

#[test]
fn clean_failure_is_reported_and_the_rest_continues() {
    let project = Project::new();
    three_dirs_with(&project, 0, "false");
    let (code, out) = clean(&project, "--todas");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Falhou: out/media"), "{out}");
    assert!(!project.root().join("out/grande").exists(), "{out}");
    assert!(!project.root().join("out/pequena").exists(), "{out}");
    assert!(project.root().join("out/media/x").exists(), "{out}");
    assert!(out.contains("Liberado: 4.0 GB no total."), "{out}");
}

#[test]
fn clean_keeps_the_neighbors_intact() {
    let project = Project::new();
    three_dirs(&project, 0);
    let (code, out) = clean(&project, "--todas");
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        fs::read_to_string(project.root().join("out/manter.txt")).unwrap(),
        "manter\n"
    );

    let rust = Project::new();
    write(
        &rust,
        "app/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
    );
    write(&rust, "app/src/lib.rs", "");
    write(&rust, "app/notas.txt", "notas\n");
    sized(rust.root(), "app/target/x", MIB);
    let (code, out) = clean(&rust, "--todas");
    assert_eq!(code, 0, "{out}");
    assert!(!rust.root().join("app/target").exists(), "{out}");
    for kept in ["app/notas.txt", "app/Cargo.toml", "app/src/lib.rs"] {
        assert!(rust.root().join(kept).exists(), "{kept} sumiu: {out}");
    }
}

#[test]
fn clean_requires_exactly_one_order() {
    let project = Project::new();
    three_dirs(&project, 0);
    for flag in ["", "--todas --atual"] {
        let (code, out) = clean(&project, flag);
        assert_eq!(code, 2, "{flag}: {out}");
    }
    for name in ["grande", "media", "pequena"] {
        assert!(project.root().join("out").join(name).join("x").exists());
    }
}

const FINISH_REVIEW_KINDS: &str = "evidence_review_kinds:\n  - print\n";

fn with_print_only_review(project: &Project) {
    let path = project.harness().join("config/tasks.yml");
    let mut in_key = false;
    let mut content: String = fs::read_to_string(&path)
        .unwrap()
        .lines()
        .filter(|line| {
            if line.starts_with("evidence_review_kinds:") {
                in_key = true;
                return false;
            }
            in_key = in_key && line.starts_with("  - ");
            !in_key
        })
        .map(|line| format!("{line}\n"))
        .collect();
    content.push_str(FINISH_REVIEW_KINDS);
    fs::write(path, content).unwrap();
}

fn finishing_task(waves: (&str, &str)) -> Project {
    let project = Project::new();
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        &format!(
            "---\nid: TASK-01\nspec: SPEC-001\ntitle: \"Tarefa\"\nstatus: in_progress\nwave: {}\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n---\n\n# TASK-01: Tarefa\n\n## Execução\n\n### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n\n### Concluída quando\n\n- [x] Pronto.\n\n  > Como comprovar: ver.\n\n## Descrição\n\nTexto.\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n",
            waves.0
        ),
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02.md",
        &format!(
            "---\nid: TASK-02\nstatus: pending\nwave: {}\n---\n",
            waves.1
        ),
    );
    write(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        "---\nid: SPEC-001\nstatus: planned\nupdated_at: x\n---\n",
    );
    with_print_only_review(&project);
    task_step(&project, "baseline");
    project
}

fn task_step(project: &Project, step: &str) -> String {
    let output = project
        .vostok()
        .args(["task", step, "SPEC-001", "TASK-01"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{step}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn finish(project: &Project) -> String {
    for step in ["tests", "regression", "evidence"] {
        task_step(project, step);
    }
    task_step(project, "finish")
}

fn over_the_limit(project: &Project, limit_gb: u32) {
    write(project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/x", MIB);
    set_build_space(
        project,
        &format!("build_space:\n  limit_gb: {limit_gb}\n  dirs: []\n"),
    );
}

#[test]
fn finish_last_of_the_wave_over_the_limit_prints_the_block() {
    let project = finishing_task(("1", "2"));
    over_the_limit(&project, 0);
    let out = finish(&project);
    let expected = [
        "## Espaço de build",
        "| Pasta | Tamanho | Em execução |",
        "| app/target | 1.0 MB | não |",
        "Total: 1.0 MB de 0 GB. Sugestão: vostok build clean --maiores",
        "Para não limpar automaticamente, peça uma regra do projeto (skill adjust-rules).",
    ];
    let mut from = 0;
    for part in expected {
        let found = out[from..].find(part);
        assert!(found.is_some(), "{part}\n{out}");
        from += found.unwrap();
    }
    let task =
        fs::read_to_string(project.root().join("vostok/work/tasks/SPEC-001/TASK-01.md")).unwrap();
    assert!(task.contains("status: done"), "{task}");
}

#[test]
fn finish_not_last_of_the_wave_does_not_measure() {
    let project = finishing_task(("1", "1"));
    over_the_limit(&project, 0);
    let out = finish(&project);
    assert!(!out.contains("## Espaço de build"), "{out}");
}

#[test]
fn finish_under_the_limit_prints_nothing_new() {
    let project = finishing_task(("1", "2"));
    write(&project, "app/Cargo.toml", "[package]\nname = \"a\"\n");
    sized(project.root(), "app/target/x", MIB);
    let out = finish(&project);
    assert!(!out.contains("Espaço de build"), "{out}");
}

#[test]
fn finish_of_the_last_task_of_the_spec_also_measures() {
    let project = finishing_task(("1", "1"));
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02.md",
        "---\nid: TASK-02\nstatus: done\nwave: 1\n---\n",
    );
    over_the_limit(&project, 0);
    let out = finish(&project);
    assert!(out.contains("## Espaço de build"), "{out}");
    assert!(out.contains("spec marcada como 'implemented'"), "{out}");
}
