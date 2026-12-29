//! Testes da localização e da gravação atômica do aval.

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::record::{Record, Target};
use super::store::{commit_with, load, location, save, save_all, Pending, Write};
use crate::commands::metrics::cursors::Lock;
use crate::commands::project::{ProjectState, Rounds};
use crate::commands::task;
use crate::harness::Harness;

const MAIN: &str = "paths:\n  specs: ./work/specs\n  tasks: ./work/tasks\n  state: ./.state\n  archive: ./work/.archive\n  projects: ./work/projects\n";
const BODY: &str = "\n# Corpo\n\n```yaml\nautonomy:\n  desde: draft\n```\n";
const OLD_BLOCK: &str = "autonomy:\n  desde: refined\n  ate: planned\n  motivo: \"antes\"\n  data: 2026-12-01T12:00:00Z\n  regra: r0\n  revogado: null\n";

fn harness() -> (TempDir, Harness) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("vostok");
    fs::create_dir_all(root.join("config")).unwrap();
    fs::write(root.join("config/main.yml"), MAIN).unwrap();
    (dir, Harness { root })
}

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn spec_file(h: &Harness, block: &str) -> PathBuf {
    let path = h.root.join("work/specs/refined/SPEC-001.md");
    put(
        &path,
        &format!("---\nid: SPEC-001\nstatus: planned\n{block}---\n{BODY}"),
    );
    path
}

fn project_file(h: &Harness) -> PathBuf {
    let dir = h.root.join("work/projects/PRJ-001");
    fs::create_dir_all(&dir).unwrap();
    ProjectState {
        id: "PRJ-001".into(),
        title: "Projeto".into(),
        status: "clear".into(),
        created_at: "2026-12-01T12:00:00Z".into(),
        decomposition_hash: None,
        approved_hash: None,
        research: "none".into(),
        research_reason: None,
        rounds: Rounds::default(),
        autonomy: None,
        paused_at: None,
        paused_reason: None,
    }
    .save(h)
    .unwrap();
    dir.join("estado.yml")
}

fn task_file(h: &Harness, state_hash: Option<&str>) -> PathBuf {
    let path = h.root.join("work/tasks/SPEC-001/TASK-01/estado.yml");
    let lines: Vec<String> = ["id: TASK-01", "spec: SPEC-001", "status: approved"]
        .map(String::from)
        .to_vec();
    let digest = state_hash.map_or_else(|| task::state_digest(&lines), str::to_string);
    put(
        &path,
        &format!("{}\n{}: {digest}\n", lines.join("\n"), task::STATE_HASH_KEY),
    );
    path
}

fn record(target: Target, desde: &str) -> Record {
    Record {
        target,
        desde: desde.into(),
        ate: "done".into(),
        pai: None,
        plano: "abc".into(),
        regra: "r1".into(),
        motivo: "vai".into(),
        data: "2026-12-09T12:00:00Z".into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn spec() -> Target {
    Target::Spec("SPEC-001".into())
}

fn project() -> Target {
    Target::Project("PRJ-001".into())
}

fn task(id: &str) -> Target {
    Target::Task {
        spec: "SPEC-001".into(),
        task: id.into(),
    }
}

fn temp_of(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.aval.tmp", path.display()))
}

#[test]
fn location_of_each_level() {
    let (_dir, h) = harness();
    let spec_path = spec_file(&h, "");
    let project_path = project_file(&h);
    let task_path = task_file(&h, None);
    let single = h.root.join("work/tasks/SPEC-001/TASK-02.md");
    put(&single, "---\nid: TASK-02\nstatus: approved\n---\n");
    assert_eq!(location(&h, &spec()).unwrap(), spec_path);
    assert_eq!(location(&h, &project()).unwrap(), project_path);
    assert_eq!(location(&h, &task("TASK-01")).unwrap(), task_path);
    assert_eq!(location(&h, &task("TASK-02")).unwrap(), single);
}

#[test]
fn location_refuses_an_archived_spec() {
    let (_dir, h) = harness();
    put(
        &h.root.join("work/.archive/SPEC-002/spec.md"),
        "---\nid: SPEC-002\n---\n",
    );
    let error = location(&h, &Target::Spec("SPEC-002".into())).unwrap_err();
    assert!(error.to_string().contains("arquivada"), "{error}");
}

#[test]
fn load_reads_an_archived_spec() {
    let (_dir, h) = harness();
    put(
        &h.root.join("work/.archive/SPEC-002/spec.md"),
        &format!("---\nid: SPEC-002\n{OLD_BLOCK}---\n"),
    );
    let loaded = load(&h, &Target::Spec("SPEC-002".into())).unwrap().unwrap();
    assert_eq!(loaded.desde, "refined");
    assert_eq!(loaded.regra, "r0");
}

#[test]
fn location_of_a_missing_item_fails() {
    let (_dir, h) = harness();
    for target in [spec(), project(), task("TASK-09")] {
        let error = location(&h, &target).unwrap_err().to_string();
        assert!(error.contains("não encontrad"), "{error}");
    }
}

#[test]
fn save_grant_on_a_spec_keeps_the_body_and_moves_the_old_block_to_history() {
    let (_dir, h) = harness();
    let path = spec_file(&h, OLD_BLOCK);
    save(&h, Write::Grant(record(spec(), "planned"))).unwrap();
    let content = read(&path);
    let history = content
        .find("\nautonomy_history:\n  - {nivel: spec")
        .unwrap();
    let block = content.find("\nautonomy:\n  nivel: spec\n  id: SPEC-001\n  desde: planned\n");
    assert!(block.is_some_and(|block| history < block), "{content}");
    assert!(
        content.contains("desde: refined, ate: planned"),
        "{content}"
    );
    assert!(content.ends_with(&format!("---\n{BODY}")), "{content}");
}

#[test]
fn save_replace_on_a_spec_does_not_add_history() {
    let (_dir, h) = harness();
    let path = spec_file(&h, OLD_BLOCK);
    let mut revoked = load(&h, &spec()).unwrap().unwrap();
    revoked.revoke("2026-12-09T13:00:00Z", "pare");
    save(&h, Write::Replace(revoked.clone())).unwrap();
    let content = read(&path);
    assert!(!content.contains("autonomy_history"), "{content}");
    assert_eq!(load(&h, &spec()).unwrap(), Some(revoked));
}

#[test]
fn save_on_the_project_replaces_autonomy_null() {
    let (_dir, h) = harness();
    let path = project_file(&h);
    let before = read(&path);
    let mut granted = record(project(), "clear");
    granted.extras = vec![("correlation_hash".into(), "abc123def456".into())];
    save(&h, Write::Grant(granted.clone())).unwrap();
    let after = read(&path);
    let unchanged = |text: &str| -> Vec<String> {
        text.lines()
            .take_while(|line| !line.starts_with("autonomy:"))
            .map(String::from)
            .collect()
    };
    assert_eq!(unchanged(&after), unchanged(&before));
    assert!(!after.contains("autonomy: null"), "{after}");
    let state = ProjectState::load(&h, "PRJ-001").unwrap();
    let pairs = state.autonomy.unwrap();
    assert!(
        pairs.contains(&("nivel".into(), "project".into())),
        "{pairs:?}"
    );
    assert_eq!(load(&h, &project()).unwrap(), Some(granted));
}

#[test]
fn save_on_a_task_keeps_state_hash_in_sync() {
    let (_dir, h) = harness();
    let path = task_file(&h, None);
    save(&h, Write::Grant(record(task("TASK-01"), "approved"))).unwrap();
    let lines: Vec<String> = read(&path).lines().map(String::from).collect();
    let block = lines.iter().position(|line| line == "autonomy:").unwrap();
    let hash_line = lines
        .iter()
        .position(|line| line.starts_with("state_hash:"))
        .unwrap();
    assert!(block < hash_line, "{lines:?}");
    assert_eq!(
        lines[hash_line],
        format!("state_hash: {}", task::state_digest(&lines))
    );
}

#[test]
fn save_on_an_edited_task_keeps_the_old_state_hash() {
    let (_dir, h) = harness();
    let path = task_file(&h, Some("0000"));
    save(&h, Write::Grant(record(task("TASK-01"), "approved"))).unwrap();
    let content = read(&path);
    assert!(content.contains("\n  nivel: task\n"), "{content}");
    assert!(content.ends_with("state_hash: 0000\n"), "{content}");
}

#[test]
fn load_of_an_illegible_block_names_the_file_and_the_field() {
    let (_dir, h) = harness();
    let path = h.root.join("work/tasks/SPEC-001/TASK-01/estado.yml");
    put(
        &path,
        "id: TASK-01\nautonomy:\n  ate: done\n  data: 2026-12-09T12:00:00Z\n",
    );
    let error = load(&h, &task("TASK-01")).unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("estado.yml"), "{text}");
    assert!(text.contains("desde"), "{text}");
}

#[test]
fn save_all_writes_nothing_when_a_temp_cannot_be_written() {
    let (_dir, h) = harness();
    let spec_path = spec_file(&h, OLD_BLOCK);
    let project_path = project_file(&h);
    let (spec_before, project_before) = (read(&spec_path), read(&project_path));
    fs::create_dir_all(temp_of(&project_path)).unwrap();
    let writes = [
        Write::Grant(record(spec(), "planned")),
        Write::Grant(record(project(), "clear")),
    ];
    let error = save_all(&h, &writes).unwrap_err().to_string();
    assert!(error.contains("nada foi gravado"), "{error}");
    assert_eq!(read(&spec_path), spec_before);
    assert_eq!(read(&project_path), project_before);
    assert!(!temp_of(&spec_path).exists());
}

#[cfg(unix)]
#[test]
fn save_all_refuses_a_read_only_file_before_writing() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, h) = harness();
    let spec_path = spec_file(&h, OLD_BLOCK);
    let project_path = project_file(&h);
    let (spec_before, project_before) = (read(&spec_path), read(&project_path));
    fs::set_permissions(&spec_path, fs::Permissions::from_mode(0o444)).unwrap();
    if fs::OpenOptions::new().append(true).open(&spec_path).is_ok() {
        // como root o arquivo abre para escrita; o teste do temporário cobre a mesma garantia
        return;
    }
    let writes = [
        Write::Grant(record(spec(), "planned")),
        Write::Grant(record(project(), "clear")),
    ];
    let error = save_all(&h, &writes).unwrap_err().to_string();
    assert!(error.contains("nada foi gravado"), "{error}");
    assert_eq!(read(&spec_path), spec_before);
    assert_eq!(read(&project_path), project_before);
}

#[test]
fn commit_restores_the_renamed_files_when_a_rename_fails() {
    let dir = TempDir::new().unwrap();
    let pending: Vec<Pending> = ["a.yml", "b.yml"]
        .iter()
        .map(|name| {
            let path = dir.path().join(name);
            put(&path, "antes\n");
            Pending {
                path,
                original: "antes\n".into(),
                updated: "depois\n".into(),
            }
        })
        .collect();
    let calls = Cell::new(0);
    let error = commit_with(&pending, |from, to| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            fs::rename(from, to)
        } else {
            Err(io::Error::other("disco cheio"))
        }
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("voltaram ao conteúdo anterior"), "{error}");
    for item in &pending {
        assert_eq!(read(&item.path), "antes\n");
        assert!(!temp_of(&item.path).exists());
    }
}

#[test]
fn save_all_refuses_the_same_item_twice() {
    let (_dir, h) = harness();
    let path = spec_file(&h, OLD_BLOCK);
    let before = read(&path);
    let writes = [
        Write::Grant(record(spec(), "planned")),
        Write::Replace(record(spec(), "planned")),
    ];
    let error = save_all(&h, &writes).unwrap_err().to_string();
    assert!(error.contains("duas vezes"), "{error}");
    assert_eq!(read(&path), before);
}

#[test]
fn save_all_waits_for_the_lock_and_gives_up() {
    let (_dir, h) = harness();
    let path = spec_file(&h, OLD_BLOCK);
    let before = read(&path);
    let _held = Lock::acquire(&h.root.join(".state/autonomy"), "aval").unwrap();
    let error = save(&h, Write::Grant(record(spec(), "planned"))).unwrap_err();
    assert_eq!(
        error.to_string(),
        "outro comando grava um aval agora; nada foi gravado: rode de novo"
    );
    assert_eq!(read(&path), before);
}

#[cfg(unix)]
#[test]
fn commit_mantem_o_link_e_a_permissao() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let dir = TempDir::new().unwrap();
    let dest = dir.path().join("real.yml");
    put(&dest, "antes\n");
    fs::set_permissions(&dest, fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.path().join("a.yml");
    symlink("real.yml", &link).unwrap();
    let pending = [Pending {
        path: link.clone(),
        original: "antes\n".into(),
        updated: "depois\n".into(),
    }];
    commit_with(&pending, |from, to| fs::rename(from, to)).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(read(&dest), "depois\n");
    let mode = fs::metadata(&dest).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o600);
}
