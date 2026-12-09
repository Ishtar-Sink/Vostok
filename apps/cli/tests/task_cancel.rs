//! Tarefa cancelada tratada como fechada e o vostok task cancel (SPEC-119).

mod common;

use common::Project;

fn write(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn read(project: &Project, relative: &str) -> String {
    std::fs::read_to_string(project.root().join(relative)).unwrap_or_default()
}

/// Troca a chave `evidence_review_kinds` do `config/tasks.yml` do projeto pelo bloco dado.
fn with_review_kinds(project: &Project, block: &str) {
    let path = "vostok/config/tasks.yml";
    let mut in_key = false;
    let mut content: String = read(project, path)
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
    content.push_str(block);
    write(project, path, &content);
}

const PRINT_ONLY_REVIEW: &str = "evidence_review_kinds:\n  - print\n";

/// Grava a tarefa em pasta, com o status, a onda e as listas dadas.
fn folder(
    project: &Project,
    id: &str,
    status: &str,
    wave: u32,
    depends_on: &str,
    closes_after: &str,
) {
    write(project, "valor.txt", "a\n");
    let dir = format!("vostok/work/tasks/SPEC-001/{id}");
    let files = [
        ("estado.yml", format!("id: {id}\nspec: SPEC-001\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: [{depends_on}]\nclosees_after_placeholder\ncovers: [RF-01]\ntype: tarefa\nlabels: [SPEC-001, simples]\nwave: {wave}\nstatus: {status}\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n").replace("closees_after_placeholder", &format!("closes_after: [{closes_after}]"))),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n".to_string()),
        ("verificacao.md", "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n".to_string()),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n".to_string()),
        ("executivo.md", "Resumo.\n".to_string()),
        ("tecnico.md", "Detalhes.\n".to_string()),
        ("registro.md", "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n".to_string()),
    ];
    for (name, content) in files {
        write(project, &format!("{dir}/{name}"), &content);
    }
}

/// `vostok task <args...> SPEC-001 <id>`.
fn task_cmd(project: &Project, args: &[&str], id: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.arg("task").args(args).args(["SPEC-001", id]);
    command
}

/// TASK-01 em execução com baseline coletado, `closes_after` dado, TASK-02 cancelada e a spec planejada.
fn legacy_running(closes_after: &str) -> Project {
    let project = Project::new();
    write(&project, "a.txt", "a\n");
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        &"---\nid: TASK-01\nspec: SPEC-001\ntitle: \"Tarefa\"\nstatus: in_progress\nclosees_after_placeholder\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n---\n\n# TASK-01: Tarefa\n\n## Execução\n\n### Baseline\n\n- `cat a.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n\n### Concluída quando\n\n- [x] Pronto.\n\n  > Como comprovar: ver.\n\n## Descrição\n\nTexto.\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n"
        .replace("closees_after_placeholder", &format!("closes_after: [{closes_after}]")),
    );
    write(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02.md",
        "---\nid: TASK-02\nstatus: cancelled\n---\n",
    );
    write(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        "---\nid: SPEC-001\nstatus: planned\nupdated_at: x\n---\n",
    );
    with_review_kinds(&project, PRINT_ONLY_REVIEW);
    task_cmd(&project, &["baseline"], "TASK-01")
        .assert()
        .success();
    project
}

/// Tira de `config/tasks.yml` a linha do status de cancelada, como num harness antigo.
fn without_cancelled_key(project: &Project) {
    let path = "vostok/config/tasks.yml";
    let content: String = read(project, path)
        .lines()
        .filter(|line| !line.starts_with("  cancelled:"))
        .map(|line| format!("{line}\n"))
        .collect();
    write(project, path, &content);
}

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).unwrap()
}

fn wave_project() -> Project {
    let project = Project::new();
    folder(&project, "TASK-01", "done", 1, "", "");
    folder(&project, "TASK-02", "cancelled", 1, "", "");
    folder(&project, "TASK-03", "pending", 2, "", "TASK-02");
    project
}

#[test]
fn task_cancel_closed_wave_with_done_and_cancelled_is_done() {
    let project = wave_project();
    let output = stdout_of(project.vostok().args(["task", "status", "SPEC-001"]));
    assert!(
        output.contains("| 1 | TASK-01, TASK-02 | done |"),
        "{output}"
    );
    assert!(output.contains("| 2 | TASK-03 | pending |"), "{output}");
    assert!(!output.contains("| TASK-03 | fechamento |"), "{output}");
}

#[test]
fn task_cancel_closed_wave_without_the_cancelled_key_uses_the_default() {
    let project = wave_project();
    without_cancelled_key(&project);
    let output = stdout_of(project.vostok().args(["task", "status", "SPEC-001"]));
    assert!(
        output.contains("| 1 | TASK-01, TASK-02 | done |"),
        "{output}"
    );
}

#[test]
fn task_cancel_closed_dependency_does_not_block_the_start() {
    let project = Project::new();
    with_review_kinds(&project, PRINT_ONLY_REVIEW);
    folder(&project, "TASK-01", "cancelled", 1, "", "");
    folder(&project, "TASK-02", "pending", 2, "TASK-01", "");
    task_cmd(&project, &["adjust", "record-manual"], "TASK-02")
        .assert()
        .success();
    task_cmd(&project, &["approve", "approve"], "TASK-02")
        .assert()
        .success();
    task_cmd(&project, &["start"], "TASK-02").assert().success();
    let state = read(&project, "vostok/work/tasks/SPEC-001/TASK-02/estado.yml");
    assert!(state.contains("\nstatus: in_progress\n"), "{state}");
}

#[test]
fn task_cancel_closed_closes_after_a_cancelled_task_lets_the_finish() {
    let project = legacy_running("TASK-02");
    for step in ["tests", "regression", "evidence", "finish"] {
        task_cmd(&project, &[step], "TASK-01").assert().success();
    }
    let task = read(&project, "vostok/work/tasks/SPEC-001/TASK-01.md");
    assert!(task.contains("\nstatus: done\n"), "{task}");
}

#[test]
fn task_cancel_closed_finish_marks_the_spec_implemented() {
    let project = legacy_running("");
    for step in ["tests", "regression", "evidence"] {
        task_cmd(&project, &[step], "TASK-01").assert().success();
    }
    let output = stdout_of(&mut task_cmd(&project, &["finish"], "TASK-01"));
    assert!(
        output
            .contains("Todas as tarefas de SPEC-001 concluídas: spec marcada como 'implemented'."),
        "{output}"
    );
    let spec = read(&project, "vostok/work/specs/refined/SPEC-001-exemplo.md");
    assert!(spec.contains("\nstatus: implemented\n"), "{spec}");
}
