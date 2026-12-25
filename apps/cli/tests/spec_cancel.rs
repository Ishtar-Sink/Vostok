//! Testes do vostok spec cancel: cancelamento com motivo e arquivamento sem documentos (SPEC-100).

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::{approval::approve_shown, failure_stderr, Project};

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) -> PathBuf {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}-x.md"));
    fs::write(
        &file,
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
    file
}

fn write_archived(project: &Project, id: &str, status: &str) {
    let folder = project.harness().join("work/.archive").join(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("spec.md"),
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
}

fn write_task(project: &Project, spec: &str, task: &str, status: &str) {
    let folder = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("estado.yml"),
        format!(
            "id: {task}\nspec: {spec}\ntitle: \"Tarefa\"\ndepends_on: []\ncloses_after: []\nstatus: {status}\nwave: 1\n"
        ),
    )
    .unwrap();
    fs::write(
        folder.join("execucao.md"),
        "### Mudar\n\n- `src/a.txt` (alterar): motivo\n",
    )
    .unwrap();
}

fn write_plan(project: &Project, spec: &str) {
    let folder = project.harness().join("work/plans");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{spec}.md")),
        format!("---\nspec: {spec}\n---\n"),
    )
    .unwrap();
}

fn write_decisions(project: &Project, spec: &str) {
    let folder = project.harness().join("work/decisoes");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(format!("{spec}.md")), "# Decisões\n").unwrap();
}

fn cancel(project: &Project, id: &str, motivo: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["spec", "cancel", id, "--motivo", motivo])
        .assert()
}

fn archived_text(project: &Project, id: &str) -> String {
    fs::read_to_string(
        project
            .harness()
            .join("work/.archive")
            .join(id)
            .join("spec.md"),
    )
    .unwrap()
}

fn stdout_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.success().get_output().stdout.clone()).unwrap()
}

fn snapshot(project: &Project) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![project.harness().join("work")];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let content = fs::read(&path).unwrap_or_default();
                files.push((path, content));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn cancel_draft_archives_the_spec_with_reason_and_date() {
    let project = Project::new();
    let draft = write_spec(&project, "draft", "SPEC-001", "draft");

    let stdout = stdout_of(cancel(&project, "SPEC-001", "não vai seguir"));

    let text = archived_text(&project, "SPEC-001");
    assert!(text.contains("\nstatus: cancelled\n"), "{text}");
    assert!(text.contains("\ncancelled_at: 20"), "{text}");
    assert!(
        text.contains("\ncancel_reason: \"não vai seguir\"\n"),
        "{text}"
    );
    let history = text
        .lines()
        .find(|line| line.starts_with("status_history: "))
        .unwrap_or_default();
    assert!(history.ends_with(" cancelled"), "{text}");
    assert!(!draft.exists());
    let archive = project.harness().join("work/.archive/SPEC-001");
    for missing in ["tasks", "plan.md", "decisoes.md", "docs"] {
        assert!(!archive.join(missing).exists(), "{missing}");
    }
    assert!(
        stdout.contains(
            "Spec SPEC-001 cancelada e arquivada em vostok/work/.archive/SPEC-001, com status 'cancelled'."
        ),
        "{stdout}"
    );
    assert!(stdout.contains("Motivo: não vai seguir"), "{stdout}");
}

#[test]
fn cancel_without_reason_or_with_blank_reason_changes_nothing() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    let before = snapshot(&project);

    let stderr = failure_stderr(project.vostok().args(["spec", "cancel", "SPEC-001"]));
    assert!(
        stderr.contains("o cancelamento precisa do motivo em --motivo; nada foi alterado"),
        "{stderr}"
    );
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "cancel", "SPEC-001", "--motivo", "   "]),
    );
    assert!(
        stderr.contains("o cancelamento precisa do motivo em --motivo; nada foi alterado"),
        "{stderr}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cancel_implemented_points_to_finalize() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "implemented");
    let before = snapshot(&project);

    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "cancel", "SPEC-001", "--motivo", "parou"]),
    );
    assert!(
        stderr.contains(
            "a SPEC-001 está implemented; uma spec implementada segue pelo vostok finalize"
        ),
        "{stderr}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cancel_archived_or_cancelled_says_it_already_ended() {
    let project = Project::new();
    write_archived(&project, "SPEC-001", "archived");
    write_archived(&project, "SPEC-002", "cancelled");
    let before = snapshot(&project);

    for (id, status) in [("SPEC-001", "archived"), ("SPEC-002", "cancelled")] {
        let stderr = failure_stderr(
            project
                .vostok()
                .args(["spec", "cancel", id, "--motivo", "parou"]),
        );
        assert!(
            stderr.contains(&format!("a {id} já terminou ({status}); nada foi alterado")),
            "{stderr}"
        );
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cancel_unknown_spec_is_refused() {
    let project = Project::new();
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "cancel", "SPEC-404", "--motivo", "parou"]),
    );
    assert!(stderr.contains("spec SPEC-404 não encontrada"), "{stderr}");
}

#[test]
fn cancel_refined_removes_the_draft_too() {
    let project = Project::new();
    let draft = write_spec(&project, "draft", "SPEC-001", "refined");
    let refined = project.harness().join("work/specs/refined/SPEC-001-x.md");
    fs::create_dir_all(refined.parent().unwrap()).unwrap();
    fs::write(
        &refined,
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: refined\n---\n\n# Corpo da refinada\n",
    )
    .unwrap();

    cancel(&project, "SPEC-001", "parou").success();

    let text = archived_text(&project, "SPEC-001");
    assert!(text.contains("# Corpo da refinada"), "{text}");
    assert!(!draft.exists());
    assert!(!refined.exists());
}

#[test]
fn cancel_planned_archives_tasks_and_decisions_without_docs() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "done");
    write_decisions(&project, "SPEC-001");

    cancel(&project, "SPEC-001", "parou").success();

    let archive = project.harness().join("work/.archive/SPEC-001");
    assert!(archive.join("tasks/TASK-01/estado.yml").is_file());
    assert!(archive.join("decisoes.md").is_file());
    assert!(!project.harness().join("work/tasks/SPEC-001").exists());
    assert!(!project.harness().join("work/decisoes/SPEC-001.md").exists());
    assert!(!archive.join("docs").exists());
    assert!(!project.root().join("docs/specs/SPEC-001").exists());
}

#[test]
fn cancel_approved_moves_the_plan_to_plan_md() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "approved");
    write_plan(&project, "SPEC-001");

    cancel(&project, "SPEC-001", "parou").success();

    assert!(project
        .harness()
        .join("work/.archive/SPEC-001/plan.md")
        .is_file());
    assert!(!project.harness().join("work/plans/SPEC-001.md").exists());
}

#[test]
fn cancel_revokes_the_aval_with_the_reason() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "refined");
    project
        .vostok()
        .args([
            "spec",
            "autonomy",
            "grant",
            "SPEC-001",
            "--ate",
            "implemented",
            "--motivo",
            "conduza",
        ])
        .assert()
        .success();

    let stdout = stdout_of(cancel(&project, "SPEC-001", "mudou o plano"));

    let text = archived_text(&project, "SPEC-001");
    assert!(text.contains("\n  revogado: 20"), "{text}");
    assert!(
        text.contains("\n  revogado_motivo: \"mudou o plano\"\n"),
        "{text}"
    );
    assert!(stdout.contains("Aval da SPEC-001 revogado."), "{stdout}");
}

#[test]
fn cancel_list_shows_the_cancelled_spec() {
    let project = Project::new();
    write_spec(&project, "draft", "SPEC-001", "draft");
    fs::write(
        project.harness().join("work/specs/draft/SPEC-002-y.md"),
        "---\nid: SPEC-002\ntitle: \"Y\"\nstatus: draft\n---\n\n# Y\n",
    )
    .unwrap();
    cancel(&project, "SPEC-001", "parou").success();
    write_archived(&project, "SPEC-003", "archived");

    let all = stdout_of(project.vostok().args(["spec", "list"]).assert());
    assert!(
        all.contains("| SPEC-001 | X | cancelled | work/.archive/SPEC-001/spec.md |"),
        "{all}"
    );
    assert!(all.contains("| SPEC-002 | Y | draft |"), "{all}");
    assert!(!all.contains("SPEC-003"), "{all}");
    let cancelled = stdout_of(
        project
            .vostok()
            .args(["spec", "list", "cancelled"])
            .assert(),
    );
    assert!(cancelled.contains("SPEC-001"), "{cancelled}");
    assert!(!cancelled.contains("SPEC-002"), "{cancelled}");
    let drafts = stdout_of(project.vostok().args(["spec", "list", "draft"]).assert());
    assert!(!drafts.contains("SPEC-001"), "{drafts}");
}

#[test]
fn cancel_new_spec_does_not_reuse_the_cancelled_id() {
    let project = Project::new();
    let first = stdout_of(project.vostok().args(["spec", "new", "Primeira"]).assert());
    assert!(first.starts_with("SPEC-001 criada em "), "{first}");
    cancel(&project, "SPEC-001", "parou").success();
    let second = stdout_of(project.vostok().args(["spec", "new", "Segunda"]).assert());
    assert!(second.starts_with("SPEC-002 criada em "), "{second}");
}

#[test]
fn cancel_with_existing_destination_changes_nothing() {
    let project = Project::new();
    let draft = write_spec(&project, "draft", "SPEC-001", "draft");
    let before = fs::read(&draft).unwrap();
    fs::create_dir_all(project.harness().join("work/.archive/SPEC-001")).unwrap();

    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "cancel", "SPEC-001", "--motivo", "parou"]),
    );
    assert!(
        stderr.contains(
            "o destino do arquivo já existe: vostok/work/.archive/SPEC-001; nada foi alterado"
        ),
        "{stderr}"
    );
    assert_eq!(fs::read(&draft).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn cancel_copy_failure_keeps_the_spec_in_place() {
    use std::os::unix::fs::PermissionsExt;

    let project = Project::new();
    let refined = write_spec(&project, "refined", "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-01", "done");
    let task = project.harness().join("work/tasks/SPEC-001/TASK-01");
    let state = task.join("estado.yml");
    fs::set_permissions(&state, fs::Permissions::from_mode(0o000)).unwrap();

    let output = project
        .vostok()
        .args(["spec", "cancel", "SPEC-001", "--motivo", "parou"])
        .output()
        .unwrap();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o644)).unwrap();

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("falha ao copiar para o arquivo; nada foi removido"),
        "{stderr}"
    );
    assert!(refined.is_file());
    assert!(task.is_dir());
    assert!(!project.harness().join("work/.archive/SPEC-001").exists());
}

fn git(project: &Project, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn git_init(project: &Project) {
    git(project, &["init", "-q"]);
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "base"]);
}

fn head(project: &Project) -> String {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(project.root())
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn write_running_task(
    project: &Project,
    spec: &str,
    task: &str,
    status: &str,
    baseline: Option<&str>,
    mudar: &[(&str, &str)],
) {
    let folder = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&folder).unwrap();
    let baseline_line = baseline
        .map(|sha| format!("baseline_commit: {sha}\n"))
        .unwrap_or_default();
    fs::write(
        folder.join("estado.yml"),
        format!(
            "id: {task}\nspec: {spec}\ntitle: \"Tarefa\"\ndepends_on: []\ncloses_after: []\nstatus: {status}\nwave: 1\n{baseline_line}"
        ),
    )
    .unwrap();
    let items: String = mudar
        .iter()
        .map(|(path, action)| format!("- `{path}` ({action}): motivo\n"))
        .collect();
    fs::write(folder.join("execucao.md"), format!("### Mudar\n\n{items}")).unwrap();
}

fn write_source(project: &Project, path: &str, content: &str) {
    let file = project.root().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

fn read_source(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn rollback(project: &Project, id: &str, confirm: bool) -> assert_cmd::assert::Assert {
    let show = ["spec", "cancel", id, "--rollback"];
    if !confirm {
        return project.vostok().args(show).assert();
    }
    approve_shown(project, &show, &[&show[..], &["--confirm"]].concat())
}

/// Spec planejada com a TASK-01 no status pedido, com o baseline no HEAD e `src/a.txt` alterado.
fn running_scenario(status: &str) -> Project {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_spec(&project, "refined", "SPEC-001", "planned");
    git_init(&project);
    let base = head(&project);
    write_running_task(
        &project,
        "SPEC-001",
        "TASK-01",
        status,
        Some(&base),
        &[("src/a.txt", "alterar")],
    );
    write_source(&project, "src/a.txt", "depois");
    project
}

/// Cenário com um arquivo alterado, um criado e um fora da spec.
fn list_scenario() -> (Project, String) {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_source(&project, "src/fora.txt", "fora");
    write_spec(&project, "refined", "SPEC-001", "planned");
    git_init(&project);
    let base = head(&project);
    write_running_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "in_progress",
        Some(&base),
        &[("src/a.txt", "alterar"), ("src/b.txt", "criar")],
    );
    write_source(&project, "src/a.txt", "depois");
    write_source(&project, "src/b.txt", "novo");
    write_source(&project, "src/fora.txt", "mexido");
    (project, base)
}

fn assert_refused_with(project: &Project, task_status: &str) {
    let before = snapshot(project);
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "cancel", "SPEC-001", "--motivo", "x"]),
    );
    assert!(
        stderr.contains(&format!(
            "a SPEC-001 tem tarefa em execução com arquivos sem commit: TASK-01 ({task_status})"
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains("vostok spec cancel SPEC-001 --rollback"),
        "{stderr}"
    );
    assert_eq!(snapshot(project), before);
    assert_eq!(read_source(project, "src/a.txt"), "depois");
}

#[test]
fn rollback_refusal_lists_the_running_task_and_offers_rollback() {
    let project = running_scenario("in_progress");
    assert_refused_with(&project, "in_progress");
}

#[test]
fn rollback_executed_task_also_blocks() {
    let project = running_scenario("executed");
    assert_refused_with(&project, "executed");
}

#[test]
fn rollback_list_shows_uncommitted_files_without_changing_anything() {
    let (project, base) = list_scenario();

    let stdout = stdout_of(rollback(&project, "SPEC-001", false));

    assert!(
        stdout.contains(&format!("- `src/a.txt` (restaurar de {}", &base[..7])),
        "{stdout}"
    );
    assert!(
        stdout.contains("- `src/b.txt` (remover): TASK-01"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Para aplicar: vostok spec cancel SPEC-001 --rollback --confirm --version"),
        "{stdout}"
    );
    assert!(!stdout.contains("src/fora.txt"), "{stdout}");
    assert_eq!(read_source(&project, "src/a.txt"), "depois");
    assert_eq!(read_source(&project, "src/b.txt"), "novo");
    assert_eq!(read_source(&project, "src/fora.txt"), "mexido");
}

#[test]
fn rollback_confirm_restores_changed_and_removes_created_files() {
    let (project, _) = list_scenario();

    let stdout = stdout_of(rollback(&project, "SPEC-001", true));

    assert!(
        stdout.contains("Rollback aplicado na SPEC-001: 2 arquivo(s)."),
        "{stdout}"
    );
    assert_eq!(read_source(&project, "src/a.txt"), "antes");
    assert!(!project.root().join("src/b.txt").exists());
    assert_eq!(read_source(&project, "src/fora.txt"), "mexido");
}

#[test]
fn rollback_keeps_the_committed_file_without_new_change() {
    let project = running_scenario("in_progress");
    write_source(&project, "src/a.txt", "commitado");
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "onda"]);
    let confirm = ["spec", "cancel", "SPEC-001", "--rollback", "--confirm"];

    let stdout = stdout_of(project.vostok().args(confirm).assert());
    assert!(
        stdout.contains("Nenhum arquivo da SPEC-001 com mudança sem commit."),
        "{stdout}"
    );
    assert_eq!(read_source(&project, "src/a.txt"), "commitado");
}

#[test]
fn rollback_restores_from_head_when_a_commit_touched_the_file() {
    let project = running_scenario("in_progress");
    write_source(&project, "src/a.txt", "commitado");
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "onda"]);
    write_source(&project, "src/a.txt", "sujo");

    rollback(&project, "SPEC-001", true).success();

    assert_eq!(read_source(&project, "src/a.txt"), "commitado");
}

#[test]
fn rollback_task_without_baseline_lists_only_created_files() {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_spec(&project, "refined", "SPEC-001", "planned");
    git_init(&project);
    write_running_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "in_progress",
        None,
        &[("src/a.txt", "alterar"), ("src/b.txt", "criar")],
    );
    write_source(&project, "src/a.txt", "depois");
    write_source(&project, "src/b.txt", "novo");

    let stdout = stdout_of(rollback(&project, "SPEC-001", false));
    assert!(
        stdout.contains("- `src/b.txt` (remover): TASK-01"),
        "{stdout}"
    );
    let skipped = stdout
        .split("Fora do rollback:")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    assert!(
        skipped.contains("- `src/a.txt`: a TASK-01 não tem baseline_commit"),
        "{stdout}"
    );

    rollback(&project, "SPEC-001", true).success();
    assert!(!project.root().join("src/b.txt").exists());
    assert_eq!(read_source(&project, "src/a.txt"), "depois");
}

#[test]
fn rollback_then_the_spec_can_be_cancelled() {
    let project = running_scenario("in_progress");

    rollback(&project, "SPEC-001", true).success();
    cancel(&project, "SPEC-001", "x").success();

    assert!(project
        .harness()
        .join("work/.archive/SPEC-001/spec.md")
        .is_file());
}

#[test]
fn rollback_confirm_requires_rollback() {
    let project = running_scenario("in_progress");
    let before = snapshot(&project);

    project
        .vostok()
        .args(["spec", "cancel", "SPEC-001", "--confirmar"])
        .assert()
        .failure();

    assert_eq!(snapshot(&project), before);
}

#[test]
fn rollback_without_git_is_refused() {
    let project = Project::new();
    write_source(&project, "src/a.txt", "antes");
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_running_task(
        &project,
        "SPEC-001",
        "TASK-01",
        "in_progress",
        None,
        &[("src/a.txt", "alterar")],
    );

    let stderr =
        failure_stderr(
            project
                .vostok()
                .args(["spec", "cancel", "SPEC-001", "--rollback"]),
        );

    assert!(
        stderr.contains("o rollback precisa de um repositório git"),
        "{stderr}"
    );
}
