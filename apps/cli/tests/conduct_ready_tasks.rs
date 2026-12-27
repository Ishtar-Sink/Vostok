//! Condução das tarefas do fluxo novo: a livre anda sem esperar a onda nem os prints (SPEC-130, TASK-09).

mod aval;
mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::json;

use aval::{conduct, conduct_grant, set_task_status, spec_grant, write_spec};
use common::detail_fixture::write_file;
use common::Project;

const BASE_DATE: &str = "2026-01-01T00:00:00Z";
const DONE_DATE: &str = "2026-01-02T00:00:00Z";
const VERIFICATION: &str = "### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `a.png` (print): `true`\n  - Título: Tela\n  - Falha: se aparecer `erro`, a tela quebrou.\n";
const RECORD: &str =
    "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n";

struct Seed<'a> {
    id: &'a str,
    status: &'a str,
    wave: u32,
    file: &'a str,
    depends_on: &'a str,
    detailed: bool,
    flow: &'a str,
}

fn seed<'a>(id: &'a str, status: &'a str, file: &'a str) -> Seed<'a> {
    Seed {
        id,
        status,
        wave: 1,
        file,
        depends_on: "",
        detailed: true,
        flow: "flow: 2\n",
    }
}

fn preparing<'a>(id: &'a str, file: &'a str) -> Seed<'a> {
    Seed {
        detailed: false,
        ..seed(id, "pending", file)
    }
}

fn task_dir(project: &Project, id: &str) -> PathBuf {
    project.harness().join("work/tasks/SPEC-001").join(id)
}

/// Grava a tarefa; a que espera a conferência ganha o print já gerado.
fn put(project: &Project, seed: &Seed) {
    let dir = task_dir(project, seed.id);
    fs::create_dir_all(dir.join("evidencias")).unwrap();
    let state = format!(
        "id: {}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: [{}]\ncloses_after: []\nstatus: {}\nwave: {}\n{}",
        seed.id, seed.depends_on, seed.status, seed.wave, seed.flow
    );
    let change = match seed.file.starts_with('#') {
        true => seed.file.to_string(),
        false => format!("- `{}` (alterar): x", seed.file),
    };
    let steps = if seed.detailed {
        "1. Faça."
    } else {
        "#{TASK_STEPS}"
    };
    let execution = format!("### Mudar\n\n{change}\n\n### Passos\n\n{steps}\n");
    for (name, text) in [
        ("estado.yml", state.as_str()),
        ("execucao.md", &execution),
        ("verificacao.md", VERIFICATION),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto.\n"),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhes.\n"),
        ("registro.md", RECORD),
        ("evidencias/a.png", "png"),
    ] {
        fs::write(dir.join(name), text).unwrap();
    }
}

fn planned(seeds: &[Seed]) -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    for seed in seeds {
        put(&project, seed);
    }
    spec_grant(&project, "SPEC-001", "implemented");
    project
}

fn vostok(project: &Project, args: &[&str]) -> String {
    let output = project.vostok().args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap()
    );
    println!(
        "\n$ vostok {}\n{text}código: {}",
        args.join(" "),
        output.status
    );
    text
}

#[track_caller]
fn assert_next(project: &Project, target: &str, expected: &str) {
    let (code, out, err) = conduct(project, &["next", target]);
    println!("\n$ vostok conduct next {target}\n{out}{err}código: {code}");
    assert!(
        out.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{out}{err}"
    );
}

fn add_state(project: &Project, id: &str, old: &str, new: &str) {
    let path = task_dir(project, id).join("estado.yml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, text.replace(old, new)).unwrap();
}

#[test]
fn ready_ct14_prepared_task_holds_only_on_a_shared_file() {
    let apart = planned(&[
        seed("TASK-01", "approved", "a.rs"),
        preparing("TASK-02", "b.rs"),
    ]);
    assert_next(&apart, "SPEC-001", "Próximo: execute-task SPEC-001 onda 1");
    let shared = planned(&[
        seed("TASK-01", "approved", "a.rs"),
        preparing("TASK-02", "a.rs"),
    ]);
    assert_next(&shared, "SPEC-001", "Próximo: adjust-task SPEC-001 TASK-02");
    let old = planned(&[
        Seed {
            flow: "",
            ..seed("TASK-01", "approved", "a.rs")
        },
        Seed {
            flow: "",
            ..preparing("TASK-02", "b.rs")
        },
    ]);
    assert_next(&old, "SPEC-001", "Próximo: adjust-task SPEC-001 TASK-02");
}

#[test]
fn ready_prepared_task_without_change_list_does_not_hold() {
    let project = planned(&[
        seed("TASK-01", "approved", "a.rs"),
        preparing("TASK-02", "#{TASK_CHANGE}"),
    ]);
    assert_next(
        &project,
        "SPEC-001",
        "Próximo: execute-task SPEC-001 onda 1",
    );
}

#[test]
fn ready_detailed_pending_task_is_approved_before_the_others_are_detailed() {
    let project = planned(&[
        seed("TASK-01", "pending", "a.rs"),
        preparing("TASK-02", "b.rs"),
    ]);
    assert_next(
        &project,
        "SPEC-001",
        "Próximo: approve-task SPEC-001 TASK-01",
    );
}

#[test]
fn ready_task_waits_for_a_file_of_a_running_task() {
    let project = planned(&[
        seed("TASK-01", "approved", "src/a.rs"),
        seed("TASK-02", "in_progress", "src"),
    ]);
    let wait = "espera TASK-02, que muda `src/a.rs`";
    assert_next(&project, "SPEC-001", &format!("Parar: a TASK-01 {wait}"));
    let shown = vostok(&project, &["task", "wave", "show", "SPEC-001", "1"]);
    assert!(shown.contains(wait), "{shown}");
    set_task_status(&project, "SPEC-001", "TASK-02", "executed");
    add_state(
        &project,
        "TASK-02",
        "closes_after: []",
        "closes_after: [TASK-01]",
    );
    assert_next(
        &project,
        "SPEC-001",
        "Próximo: execute-task SPEC-001 onda 1",
    );
}

#[test]
fn ready_ct15_free_task_goes_on_and_prints_are_asked_once() {
    let project = planned(&[
        seed("TASK-01", "awaiting_review", "a.rs"),
        seed("TASK-02", "awaiting_review", "b.rs"),
        Seed {
            wave: 2,
            ..seed("TASK-03", "approved", "c.rs")
        },
    ]);
    assert_next(
        &project,
        "SPEC-001",
        "Próximo: execute-task SPEC-001 onda 2",
    );
    set_task_status(&project, "SPEC-001", "TASK-03", "cancelled");
    assert_next(
        &project,
        "SPEC-001",
        "Parar: aguardando conferência do usuário: TASK-01 (EV-01 a.png), TASK-02 (EV-01 a.png)",
    );
}

#[test]
fn ready_cb11_stops_when_everything_left_depends_on_a_print() {
    let project = planned(&[
        seed("TASK-01", "awaiting_review", "a.rs"),
        Seed {
            wave: 2,
            depends_on: "TASK-01",
            ..seed("TASK-02", "approved", "b.rs")
        },
        Seed {
            wave: 2,
            ..seed("TASK-03", "approved", "a.rs")
        },
    ]);
    assert_next(
        &project,
        "SPEC-001",
        "Parar: aguardando conferência do usuário: TASK-01 (EV-01 a.png)",
    );
}

fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(["-c", "commit.gpgsign=false"])
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .env("GIT_AUTHOR_DATE", BASE_DATE)
        .env("GIT_COMMITTER_DATE", BASE_DATE)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Marca a tarefa como concluída, com os arquivos entregues e a linha do registro.
fn finish(project: &Project, id: &str, file: &str) {
    set_task_status(project, "SPEC-001", id, "done");
    let dir = task_dir(project, id);
    let changes = json!({ "base": "abc", "reason": null, "files": [{ "path": file }] });
    fs::write(dir.join("mudancas.json"), changes.to_string()).unwrap();
    let row = format!("| 1 | {DONE_DATE} | conclusão | done | x |\n");
    fs::write(dir.join("registro.md"), format!("{RECORD}{row}")).unwrap();
}

/// Projeto com git em que cada tarefa mudou o arquivo dela depois do primeiro commit.
fn changed(seeds: &[Seed]) -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    for seed in seeds {
        write_file(&project, seed.file, "um\n");
    }
    git(&project, &["init", "-q", "-b", "main"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let head = git(&project, &["rev-parse", "HEAD"]);
    for seed in seeds {
        put(&project, seed);
        write_file(&project, seed.file, "dois\n");
        match seed.status {
            "done" => finish(&project, seed.id, seed.file),
            _ => add_state(
                &project,
                seed.id,
                "flow: 2\n",
                &format!("flow: 2\nbaseline_commit: {head}\n"),
            ),
        }
    }
    spec_grant(&project, "SPEC-001", "implemented");
    project
}

const PROPOSE: [&str; 6] = ["task", "commit", "propose", "SPEC-001", "--onda", "1"];

#[test]
fn ready_ct16_commit_of_done_tasks_does_not_wait_for_prints() {
    let project = changed(&[
        seed("TASK-01", "done", "a.txt"),
        seed("TASK-02", "awaiting_review", "b.txt"),
    ]);
    assert_next(
        &project,
        "SPEC-001",
        "Próximo: approve-commit SPEC-001 onda 1",
    );
    let proposed = vostok(&project, &PROPOSE);
    assert!(proposed.contains("a.txt"), "{proposed}");
    assert!(
        proposed.contains("- b.txt: fora dos commits propostos"),
        "{proposed}"
    );
    assert!(
        proposed.contains("TASK-02: a tarefa ainda está em awaiting_review"),
        "{proposed}"
    );
}

#[test]
fn ready_cb10_shared_file_is_committed_with_the_print_task() {
    let project = changed(&[
        seed("TASK-01", "done", "a.txt"),
        seed("TASK-02", "awaiting_review", "a.txt"),
        seed("TASK-03", "done", "c.txt"),
    ]);
    let blocked = "Bloqueado: TASK-01: a.txt também mudado pela TASK-02, ainda aberta";
    let proposed = vostok(&project, &PROPOSE);
    assert!(proposed.contains("c.txt"), "{proposed}");
    assert!(proposed.contains(blocked), "{proposed}");
    git(&project, &["add", "c.txt"]);
    git(&project, &["commit", "-qm", "c"]);
    assert_next(
        &project,
        "SPEC-001",
        "Parar: aguardando conferência do usuário: TASK-02 (EV-01 a.png)",
    );
    finish(&project, "TASK-02", "a.txt");
    let joined = vostok(&project, &PROPOSE);
    assert!(
        joined
            .lines()
            .any(|line| line.contains("TASK-01") && line.contains("TASK-02")),
        "{joined}"
    );
    assert!(!joined.contains("Bloqueado"), "{joined}");
}

#[test]
fn ready_task_aval_lists_prints_and_shared_files() {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    put(&project, &seed("TASK-01", "approved", "a.rs"));
    put(&project, &seed("TASK-02", "in_progress", "a.rs"));
    conduct_grant(&project, "SPEC-001/TASK-01", "done");
    assert_next(
        &project,
        "SPEC-001/TASK-01",
        "Parar: a TASK-01 espera TASK-02, que muda `a.rs`",
    );
    set_task_status(&project, "SPEC-001", "TASK-01", "awaiting_review");
    assert_next(
        &project,
        "SPEC-001/TASK-01",
        "Parar: a TASK-01 espera a conferência das evidências pelo usuário: EV-01 a.png",
    );
}

#[test]
fn ready_invalid_flow_stops_the_conduct() {
    let project = planned(&[seed("TASK-01", "approved", "a.rs")]);
    add_state(&project, "TASK-01", "flow: 2", "flow: x");
    let (code, out, err) = conduct(&project, &["next", "SPEC-001"]);
    println!("\n$ vostok conduct next SPEC-001\n{out}{err}código: {code}");
    assert!(
        out.contains("Parar: não foi possível ler SPEC-001"),
        "{out}{err}"
    );
    assert!(out.contains("flow"), "{out}{err}");
}
