//! Testes da coleta de métricas pela transcrição (SPEC-104, TASK-02).

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use common::metrics::*;
use common::Project;
use vostok::manifest::VERSION;

const MARKER: &str = "SEGREDO-XYZ";

fn project_with_task() -> Project {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    project
}

/// Coleta `content` gravado em `relative` com o evento `Stop` e exige saída 0.
fn collect_file(project: &Project, relative: &str, content: &str) -> std::process::Output {
    let path = write_transcript(project, relative, content);
    let output = collect(project, &hook_input(&path, "Stop"));
    assert!(output.status.success(), "{}", stderr(&output));
    output
}

fn lines_from(content: &str, first: &str) -> String {
    let start = content.find(first).expect("linha na fixture");
    let start = content[..start].rfind('\n').map_or(0, |at| at + 1);
    content[start..].to_string()
}

#[test]
fn collect_incremental_counts_each_message_once() {
    let project = project_with_task();
    let path = write_transcript(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    let input = hook_input(&path, "Stop");
    assert!(collect(&project, &input).status.success());
    let task = metrics(&project, "SPEC-900", "TASK-01");
    let totals = (
        task.calls,
        task.input,
        task.cache_read,
        task.cache_write,
        task.output,
    );
    assert_eq!(totals, (10, 100, 10000, 1000, 200));
    assert_eq!((task.equivalent, task.turns), (4100, 1));
    assert_eq!(task.source, "transcript");
    assert_eq!(unscoped(&project).calls, 1);

    append(&path, &fixture("principal-mais-5.jsonl"));
    assert!(collect(&project, &input).status.success());
    let task = metrics(&project, "SPEC-900", "TASK-01");
    let totals = (
        task.calls,
        task.input,
        task.cache_read,
        task.cache_write,
        task.output,
    );
    assert_eq!(totals, (15, 150, 15000, 1500, 300));
    assert_eq!((task.equivalent, task.turns), (6150, 2));
    let cursors = fs::read_to_string(project.harness().join(".state/metrics/cursors.yml"))
        .expect("ler os cursores");
    let size = fs::metadata(&path).expect("tamanho").len();
    assert!(cursors.contains(&format!("offset: {size}")), "{cursors}");
}

#[test]
fn collect_repeated_message_lines_count_one_call() {
    let project = project_with_task();
    let content = fixture("principal.jsonl");
    let end = content.find("msg_p02").expect("msg_p02");
    let end = content[..end].rfind('\n').expect("fim da linha") + 1;
    collect_file(&project, "t/s1.jsonl", &content[..end]);
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!((task.calls, task.input), (1, 10));
}

#[test]
fn collect_skips_invalid_lines_without_warning() {
    let project = project_with_task();
    let output = collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    let err = stderr(&output);
    assert!(!err.contains("json") && !err.contains("Aviso"), "{err}");
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 10);
}

#[test]
fn collect_same_input_twice_changes_nothing() {
    let project = project_with_task();
    let path = write_transcript(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    let input = hook_input(&path, "Stop");
    let files = [
        metrics_path(&project, "SPEC-900", "TASK-01"),
        project.harness().join("work/metrics/sem-escopo.yml"),
        project.harness().join(".state/metrics/cursors.yml"),
    ];
    assert!(collect(&project, &input).status.success());
    let before: Vec<Vec<u8>> = files.iter().map(|f| fs::read(f).expect("ler")).collect();
    assert!(collect(&project, &input).status.success());
    let after: Vec<Vec<u8>> = files.iter().map(|f| fs::read(f).expect("ler")).collect();
    assert_eq!(before, after);
}

#[test]
fn collect_shrunk_transcript_restarts_without_double_count() {
    let project = project_with_task();
    let content = fixture("principal.jsonl");
    let path = write_transcript(&project, "t/s1.jsonl", &content);
    collect_file(&project, "t/s1.jsonl", &content);
    let shrunk = lines_from(&content, "msg_p05") + &fixture("principal-mais-5.jsonl");
    assert!(shrunk.len() < content.len());
    fs::write(&path, shrunk).expect("regravar");
    let output = collect(&project, &hook_input(&path, "Stop"));
    assert!(output.status.success());
    assert!(stderr(&output).contains("encolheu"), "{}", stderr(&output));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 15);
}

#[test]
fn collect_records_time_waits_context_and_truncation() {
    let project = project_with_task();
    collect_file(&project, "t/s1.jsonl", &fixture("tempo.jsonl"));
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!(task.calls, 4);
    assert_eq!(
        (task.active_seconds, task.waits, task.wait_seconds),
        (120, 1, 900)
    );
    assert_eq!((task.max_context, task.main_max_context), (182000, 182000));
    assert_eq!(task.truncated_outputs, 1);
    assert_eq!(task.version, VERSION);
    assert_eq!(task.versions_seen, vec![VERSION.to_string()]);
}

#[test]
fn collect_scope_follows_last_task_id() {
    let project = project_with_task();
    collect_file(&project, "t/s1.jsonl", &fixture("escopos.jsonl"));
    let free = unscoped(&project);
    assert_eq!((free.calls, free.input), (4, 1030));
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!((task.calls, task.input), (2, 200));
    assert!(!metrics_path(&project, "SPEC-900", "TASK-77").exists());
}

#[test]
fn collect_reads_subagent_transcripts() {
    let project = project_with_task();
    task_dir(&project, "SPEC-900", "TASK-02");
    let main = write_transcript(&project, "t/s2.jsonl", &fixture("principal-sem-id.jsonl"));
    write_transcript(
        &project,
        "t/s2/subagents/agent-a1.jsonl",
        &fixture("subagente.jsonl"),
    );
    write_transcript(&project, "t/s2/subagents/agent-a1.meta.json", "{}");
    let output = collect(&project, &hook_input(&main, "SubagentStop"));
    assert!(output.status.success(), "{}", stderr(&output));
    let task = metrics(&project, "SPEC-900", "TASK-02");
    assert_eq!((task.calls, task.turns), (4, 0));
    assert_eq!((task.max_context, task.main_max_context), (1110, 0));
    assert_eq!(unscoped(&project).calls, 3);
}

#[test]
fn collect_keeps_versions_seen_when_version_changes() {
    let project = project_with_task();
    let path = metrics_path(&project, "SPEC-900", "TASK-01");
    fs::create_dir_all(path.parent().expect("pasta")).expect("criar a pasta");
    let old = "spec: SPEC-900\ntask: TASK-01\nsource: transcript\nversion: 0.0.1\n\
               versions_seen: [0.0.1]\ncalls: 5\n";
    fs::write(&path, old).expect("gravar o arquivo antigo");
    collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!((task.calls, task.version.as_str()), (15, VERSION));
    assert_eq!(
        task.versions_seen,
        vec!["0.0.1".to_string(), VERSION.to_string()]
    );
}

#[test]
fn collect_disabled_writes_nothing() {
    let project = project_with_task();
    let config = project.harness().join("config/metrics.yml");
    let text = fs::read_to_string(&config).expect("ler metrics.yml");
    assert!(text.contains("enabled: true"));
    fs::write(&config, text.replace("enabled: true", "enabled: false")).expect("gravar");
    collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    assert!(!project.harness().join("work/metrics").exists());
    assert!(!project.harness().join(".state/metrics").exists());
}

#[test]
fn collect_without_config_uses_defaults() {
    let project = project_with_task();
    fs::remove_file(project.harness().join("config/metrics.yml")).expect("apagar metrics.yml");
    collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").equivalent, 4100);
}

fn assert_warns(project: &Project, stdin: &str) {
    let output = collect(project, stdin);
    assert!(output.status.success());
    assert!(stderr(&output).contains("Aviso"), "{}", stderr(&output));
}

#[test]
fn collect_failures_warn_and_exit_zero() {
    let project = project_with_task();
    assert_warns(
        &project,
        &hook_input(Path::new("/nao/existe.jsonl"), "Stop"),
    );
    assert_warns(&project, "lixo");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = project.harness().join("work/metrics");
        fs::create_dir_all(&dir).expect("criar work/metrics");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).expect("permissão");
        let path = write_transcript(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
        assert_warns(&project, &hook_input(&path, "Stop"));
        let missing = !metrics_path(&project, "SPEC-900", "TASK-01").exists();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("permissão");
        assert!(missing);
    }
}

fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn collect_never_stores_conversation_text() {
    let project = project_with_task();
    collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    collect_file(&project, "t/s3.jsonl", &fixture("tempo.jsonl"));
    let mut files = files_under(&project.harness().join("work/metrics"));
    files.extend(files_under(&project.harness().join(".state/metrics")));
    assert!(files.len() >= 3, "{files:?}");
    for file in files {
        let text = fs::read_to_string(&file).expect("ler");
        for forbidden in [MARKER, "pedido inventado", "vostok task start"] {
            assert!(
                !text.contains(forbidden),
                "{forbidden} em {}",
                file.display()
            );
        }
    }
}

fn lock_path(project: &Project) -> std::path::PathBuf {
    let dir = project.harness().join(".state/metrics/locks");
    fs::create_dir_all(&dir).expect("criar a pasta das travas");
    let path = dir.join("SPEC-900-TASK-01.lock");
    fs::write(&path, "").expect("criar a trava");
    path
}

#[test]
fn collect_busy_lock_keeps_cursor() {
    let project = project_with_task();
    let lock = lock_path(&project);
    let path = write_transcript(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    let input = hook_input(&path, "Stop");
    let output = collect(&project, &input);
    assert!(output.status.success());
    assert!(stderr(&output).contains("trava"), "{}", stderr(&output));
    assert!(!metrics_path(&project, "SPEC-900", "TASK-01").exists());
    assert!(!project
        .harness()
        .join("work/metrics/sem-escopo.yml")
        .exists());
    fs::remove_file(&lock).expect("apagar a trava");
    assert!(collect(&project, &input).status.success());
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 10);
}

#[test]
fn collect_removes_stale_lock() {
    let project = project_with_task();
    let lock = lock_path(&project);
    let old = SystemTime::now() - Duration::from_secs(120);
    let file = fs::File::options()
        .write(true)
        .open(&lock)
        .expect("abrir a trava");
    file.set_modified(old).expect("mudar a data da trava");
    collect_file(&project, "t/s1.jsonl", &fixture("principal.jsonl"));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 10);
}

fn spawn_collect(project: &Project, input: String) -> std::process::Child {
    let mut child = Command::new(assert_cmd::cargo::cargo_bin("vostok"))
        .args(["metrics", "collect"])
        .current_dir(project.root())
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("disparar a coleta");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(input.as_bytes()).expect("escrever o stdin");
    child
}

#[test]
fn collect_parallel_runs_add_up() {
    let project = project_with_task();
    let a = write_transcript(&project, "t/a.jsonl", &fixture("principal.jsonl"));
    let b = write_transcript(&project, "t/b.jsonl", &fixture("principal.jsonl"));
    let first = spawn_collect(&project, hook_input(&a, "Stop"));
    let second = spawn_collect(&project, hook_input(&b, "Stop"));
    for child in [first, second] {
        let output = child.wait_with_output().expect("esperar a coleta");
        assert!(output.status.success(), "{}", stderr(&output));
    }
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 20);
    assert_eq!(unscoped(&project).calls, 2);
}

fn many_calls() -> String {
    let mut content = fixture("tempo.jsonl")
        .lines()
        .next()
        .expect("msg_t0")
        .to_string();
    content.push('\n');
    for n in 0..500 {
        let (minute, second) = (n / 60, n % 60);
        let line = serde_json::json!({
            "type": "assistant",
            "timestamp": format!("2026-12-01T12:{minute:02}:{second:02}.000Z"),
            "message": { "id": format!("msg_n{n:03}"), "role": "assistant", "content": [],
                "usage": { "input_tokens": 1, "cache_read_input_tokens": 1,
                    "cache_creation_input_tokens": 1, "output_tokens": 1 } }
        });
        content.push_str(&format!("{line}\n"));
    }
    content
}

#[test]
fn collect_500_new_lines_under_two_seconds() {
    let project = project_with_task();
    let path = write_transcript(&project, "t/s1.jsonl", &many_calls());
    let input = hook_input(&path, "Stop");
    let started = Instant::now();
    let output = collect(&project, &input);
    let elapsed = started.elapsed();
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 500);
}
