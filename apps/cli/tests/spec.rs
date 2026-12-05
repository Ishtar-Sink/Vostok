//! Testes de integração dos comandos `spec`: equivalência com as fixtures dos scripts bash
//! (`tests/fixtures/golden/spec`) e cenários de erro fora delas.

mod common;

use std::fs;

use common::golden::assert_group;
use common::{failure_stderr, Project};

#[test]
fn golden_spec() {
    assert_group("spec");
}

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

#[test]
fn list_without_specs_reports_none() {
    let project = Project::new();
    let stdout = stdout_of(project.vostok().args(["spec", "list"]));
    assert_eq!(stdout, "Nenhuma spec encontrada.\n");
}

#[test]
fn new_with_blank_title_fails_without_creating_files() {
    let project = Project::new();
    let stderr = failure_stderr(project.vostok().args(["spec", "new", "   "]));
    assert!(stderr.contains("Erro: título inválido"), "{stderr}");
    assert!(!project.harness().join("work/specs/draft").exists());
}

#[test]
fn new_with_title_without_letters_fails() {
    let project = Project::new();
    let stderr = failure_stderr(project.vostok().args(["spec", "new", "!!!"]));
    assert!(
        stderr.contains("o título precisa ter ao menos uma letra ou número"),
        "{stderr}"
    );
}

#[test]
fn new_advances_the_sequence_and_lists_from_a_subfolder() {
    let project = Project::new();
    let first = stdout_of(project.vostok().args(["spec", "new", "Primeira"]));
    let second = stdout_of(project.vostok().args(["spec", "new", "Segunda"]));
    assert!(first.starts_with("SPEC-001 criada em "), "{first}");
    assert!(second.starts_with("SPEC-002 criada em "), "{second}");

    fs::create_dir_all(project.root().join("a/b")).unwrap();
    let listed = stdout_of(project.vostok_in("a/b").args(["spec", "list", "draft"]));
    assert!(
        listed.contains("| SPEC-001 | Primeira | draft |"),
        "{listed}"
    );
    assert!(
        listed.contains("| SPEC-002 | Segunda | draft |"),
        "{listed}"
    );
}

#[test]
fn refine_unknown_spec_fails() {
    let project = Project::new();
    let stderr = failure_stderr(project.vostok().args(["spec", "refine", "SPEC-404", "fix"]));
    assert!(
        stderr.contains("Erro: spec SPEC-404 não encontrada em "),
        "{stderr}"
    );
}

#[test]
fn refine_twice_refuses_the_existing_refined_spec() {
    let project = Project::new();
    project
        .vostok()
        .args(["spec", "new", "Dupla"])
        .assert()
        .success();
    project
        .vostok()
        .args(["spec", "refine", "SPEC-001", "study"])
        .assert()
        .success();
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "refine", "SPEC-001", "study"]),
    );
    assert!(
        stderr.contains("Erro: a spec refinada já existe: "),
        "{stderr}"
    );
}

#[test]
fn record_without_summary_shows_usage() {
    let project = Project::new();
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "adjust", "record", "SPEC-001"]),
    );
    assert!(
        stderr.starts_with("Erro: Uso: vostok spec adjust"),
        "{stderr}"
    );
}

#[test]
fn approve_unknown_spec_fails() {
    let project = Project::new();
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "approve", "approve", "SPEC-404"]),
    );
    assert!(
        stderr.contains("Erro: spec refinada SPEC-404 não encontrada em "),
        "{stderr}"
    );
}

#[test]
fn approve_records_the_status_history() {
    let project = Project::new();
    let spec = |args: &[&str]| {
        let mut command = project.vostok();
        command.args(["spec"]).args(args);
        command.assert().success();
    };
    spec(&["new", "Exemplo"]);
    spec(&["refine", "SPEC-001", "improvement"]);
    let file = project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md");
    let filler = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fill-refined.py"
    );
    std::process::Command::new("python3")
        .arg(filler)
        .arg(&file)
        .status()
        .expect("preenche a spec")
        .success()
        .then_some(())
        .expect("fill-refined.py terminou com erro");
    fs::write(project.root().join("AGENTS.md"), "").unwrap();
    spec(&["adjust", "record-manual", "SPEC-001"]);
    let hash = |content: &str| {
        content
            .lines()
            .find(|line| line.starts_with("content_hash: "))
            .unwrap()
            .to_string()
    };
    let before = hash(&fs::read_to_string(&file).unwrap());
    spec(&["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    let history = content
        .lines()
        .find(|line| line.starts_with("status_history: "))
        .unwrap_or_else(|| panic!("sem status_history: {content}"));
    assert!(history.ends_with(" approved"), "{history}");
    assert_eq!(hash(&content), before);
}

fn refined_spec(project: &Project) -> std::path::PathBuf {
    refined_spec_with(project, &[])
}

/// Como `refined_spec`, com variáveis a mais para o `fill-refined.py` (`VAR=valor`).
fn refined_spec_with(project: &Project, fill: &[&str]) -> std::path::PathBuf {
    let spec = |args: &[&str]| {
        let mut command = project.vostok();
        command.args(["spec"]).args(args);
        command.assert().success();
    };
    spec(&["new", "Exemplo"]);
    spec(&["refine", "SPEC-001", "improvement"]);
    let file = project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md");
    let filler = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fill-refined.py"
    );
    std::process::Command::new("python3")
        .arg(filler)
        .arg(&file)
        .args(fill)
        .status()
        .expect("preenche a spec")
        .success()
        .then_some(())
        .expect("fill-refined.py terminou com erro");
    fs::write(project.root().join("AGENTS.md"), "").unwrap();
    spec(&["adjust", "record-manual", "SPEC-001"]);
    file
}

fn status_history(file: &std::path::Path) -> String {
    fs::read_to_string(file)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("status_history: "))
        .unwrap_or_default()
        .to_string()
}

fn run_spec(project: &Project, args: &[&str]) {
    let mut command = project.vostok();
    command.args(["spec"]).args(args);
    command.assert().success();
}

#[test]
fn adjust_history_records_the_return_to_refined() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    run_spec(
        &project,
        &["adjust", "record", "SPEC-001", "Ajuste de teste"],
    );
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: refined\n"), "{content}");
    let history = status_history(&file);
    let entries: Vec<&str> = history.split("; ").collect();
    assert_eq!(entries.len(), 2, "{history}");
    assert!(entries[0].ends_with(" approved"), "{history}");
    assert!(entries[1].ends_with(" refined"), "{history}");
}

#[test]
fn adjust_history_manual_adjust_records_the_return_to_refined() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        content.replacen("Objetivo.", "Objetivo editado à mão.", 1),
    )
    .unwrap();
    run_spec(&project, &["adjust", "record-manual", "SPEC-001"]);
    let history = status_history(&file);
    assert!(history.ends_with(" refined"), "{history}");
    assert_eq!(history.split("; ").count(), 2, "{history}");
}

#[test]
fn adjust_history_unchanged_for_a_refined_spec() {
    let project = Project::new();
    let file = refined_spec(&project);
    let before = status_history(&file);
    run_spec(
        &project,
        &["adjust", "record", "SPEC-001", "Ajuste de teste"],
    );
    assert_eq!(status_history(&file), before);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: refined\n"), "{content}");
}

#[test]
fn chat_aval_spec_approve_without_aval_file() {
    let project = Project::new();
    let file = refined_spec(&project);
    let mut config = fs::OpenOptions::new()
        .append(true)
        .open(project.harness().join("config/main.yml"))
        .unwrap();
    std::io::Write::write_all(&mut config, b"approval_lock: true\n").unwrap();
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: approved\n"), "{content}");
    assert!(!content.contains("approved_by"), "{content}");
    assert!(!project.harness().join("work/avais").exists());
}

#[test]
fn chat_aval_spec_with_approved_by_painel_is_read() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        content.replacen(
            "\nstatus: approved\n",
            "\nstatus: approved\napproved_by: painel\n",
            1,
        ),
    )
    .unwrap();
    run_spec(&project, &["adjust", "validate", "SPEC-001"]);
    let output = project.vostok().args(["spec", "list"]).assert().success();
    let listed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(listed.contains("SPEC-001"), "{listed}");
}

// --- Componentes afetados prontos para o plano (SPEC-015) ---

fn refined_with_components(project: &Project, components: &str, contracts: &str) {
    project
        .vostok()
        .args(["spec", "new", "Exemplo"])
        .assert()
        .success();
    project
        .vostok()
        .args(["spec", "refine", "SPEC-001", "improvement"])
        .assert()
        .success();
    let file = project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md");
    let content = fs::read_to_string(&file).expect("spec refinada");
    let content = content
        .replace("#{AFFECTED_COMPONENTS}", components)
        .replace("#{CONTRACTS}", contracts);
    fs::write(&file, content).expect("grava a spec refinada");
}

fn existing(project: &Project, paths: &[&str]) {
    for path in paths {
        let full = project.root().join(path);
        if path.ends_with('/') {
            fs::create_dir_all(&full).expect("cria a pasta");
        } else {
            fs::create_dir_all(full.parent().expect("pasta-pai")).expect("cria a pasta-pai");
            fs::write(&full, "").expect("cria o arquivo");
        }
    }
}

fn component_row(path: &str, action: &str) -> String {
    format!("| `{path}` | {action} | Motivo. |")
}

fn validate_stderr(project: &Project) -> String {
    failure_stderr(project.vostok().args(["spec", "validate", "SPEC-001"]))
}

const FOLDER_ALTER_MESSAGE: &str =
    "'apps/cli/src' é uma pasta; com a ação 'alterar', liste os arquivos ou as subpastas que mudam";

fn alter_folder_project() -> Project {
    let project = Project::new();
    existing(&project, &["apps/cli/src/main.rs"]);
    refined_with_components(
        &project,
        &component_row("apps/cli/src", "alterar"),
        "Sem caminhos.",
    );
    project
}

#[test]
fn components_folder_with_a_cited_path_is_refused() {
    let project = Project::new();
    existing(&project, &["apps/web/src/billing.ts"]);
    refined_with_components(
        &project,
        &component_row("apps/web", "alterar"),
        "O arquivo `apps/web/src/billing.ts` muda.",
    );
    let stderr = validate_stderr(&project);
    assert!(stderr.lines().any(|line| line == "'apps/web' contém caminhos citados na spec (apps/web/src/billing.ts); liste os caminhos específicos no lugar da pasta"), "{stderr}");
    assert!(!stderr.contains("'apps/web' é uma pasta"), "{stderr}");
}

#[test]
fn components_folder_that_contains_another_component_is_refused() {
    let project = Project::new();
    let rows = format!(
        "{}\n{}",
        component_row("apps/server", "criar"),
        component_row("apps/server/src/notes", "criar")
    );
    refined_with_components(&project, &rows, "Sem caminhos.");
    let stderr = validate_stderr(&project);
    assert!(stderr.lines().any(|line| line == "'apps/server' contém caminhos citados na spec (apps/server/src/notes); liste os caminhos específicos no lugar da pasta"), "{stderr}");
    assert!(!stderr.contains("'apps/server/src/notes'"), "{stderr}");
}

#[test]
fn components_existing_folder_with_alter_is_refused() {
    let project = alter_folder_project();
    let stderr = validate_stderr(&project);
    assert!(
        stderr.lines().any(|line| line == FOLDER_ALTER_MESSAGE),
        "{stderr}"
    );
    assert!(!stderr.contains("contém caminhos citados"), "{stderr}");
}

#[test]
fn components_new_folder_and_removed_folder_stay_accepted() {
    let project = Project::new();
    existing(&project, &["apps/antigo/legado.ts"]);
    let rows = format!(
        "{}\n{}",
        component_row("apps/novo", "criar"),
        component_row("apps/antigo", "remover")
    );
    refined_with_components(
        &project,
        &rows,
        "O arquivo `apps/antigo/legado.ts` sai junto.",
    );
    let stderr = validate_stderr(&project);
    assert!(!stderr.contains("'apps/novo'"), "{stderr}");
    assert!(!stderr.contains("'apps/antigo'"), "{stderr}");
}

#[test]
fn components_message_lists_three_cited_paths_in_alphabetical_order() {
    let project = Project::new();
    refined_with_components(
        &project,
        &component_row("apps/web", "criar"),
        "`apps/web/e.ts` `apps/web/b.ts` `apps/web/d.ts` `apps/web/a.ts` `apps/web/c.ts` `apps/web/a.ts`",
    );
    let stderr = validate_stderr(&project);
    assert!(stderr.contains("'apps/web' contém caminhos citados na spec (apps/web/a.ts, apps/web/b.ts, apps/web/c.ts, ...); liste os caminhos específicos no lugar da pasta"), "{stderr}");
}

#[test]
fn components_adjust_and_approve_validation_use_the_same_rules() {
    let project = alter_folder_project();
    let adjust = failure_stderr(
        project
            .vostok()
            .args(["spec", "adjust", "validate", "SPEC-001"]),
    );
    assert!(adjust.contains(FOLDER_ALTER_MESSAGE), "{adjust}");
    let line = format!("validação: {FOLDER_ALTER_MESSAGE}");
    let validate = failure_stderr(
        project
            .vostok()
            .args(["spec", "approve", "validate", "SPEC-001"]),
    );
    assert!(validate.contains(&line), "{validate}");
    let approve = failure_stderr(
        project
            .vostok()
            .args(["spec", "approve", "approve", "SPEC-001"]),
    );
    assert!(approve.contains("nada foi alterado"), "{approve}");
    assert!(approve.contains(&line), "{approve}");
}

#[test]
fn components_trailing_slash_is_treated_as_the_folder() {
    let project = Project::new();
    existing(&project, &["apps/web/a.ts"]);
    refined_with_components(
        &project,
        &component_row("apps/web/", "alterar"),
        "Muda `apps/web/a.ts`.",
    );
    let stderr = validate_stderr(&project);
    assert!(
        stderr.contains("'apps/web' contém caminhos citados na spec (apps/web/a.ts)"),
        "{stderr}"
    );
}

#[test]
fn components_own_path_and_prefix_lookalike_do_not_count() {
    let project = Project::new();
    refined_with_components(
        &project,
        &component_row("apps/web", "criar"),
        "A pasta `apps/web` nasce aqui; `apps/web/` também é citada; `apps/webapp/x.ts` é outra coisa.",
    );
    let stderr = validate_stderr(&project);
    assert!(!stderr.contains("contém caminhos citados"), "{stderr}");
}

#[test]
fn components_existing_file_with_alter_and_dash_row_stay_accepted() {
    let project = Project::new();
    existing(&project, &["apps/cli/Cargo.toml"]);
    let rows = format!(
        "{}\n| - | - | - |",
        component_row("apps/cli/Cargo.toml", "alterar")
    );
    refined_with_components(&project, &rows, "Sem caminhos.");
    let stderr = validate_stderr(&project);
    assert!(!stderr.contains("é uma pasta"), "{stderr}");
    assert!(!stderr.contains("contém caminhos citados"), "{stderr}");
    assert!(!stderr.contains("ação inválida para '-'"), "{stderr}");
    assert!(!stderr.contains("'-' não existe"), "{stderr}");
}

#[test]
fn components_cited_paths_with_spaces_templates_or_in_code_blocks_do_not_count() {
    let project = Project::new();
    refined_with_components(
        &project,
        &component_row("apps/web", "criar"),
        "Comando `apps/web/a b.ts` com espaço, moldes `apps/web/<modulo>` e `apps/web/*.ts`.\n```\n`apps/web/x.ts`\n```",
    );
    let stderr = validate_stderr(&project);
    assert!(!stderr.contains("contém caminhos citados"), "{stderr}");
}

fn planned_spec(project: &Project) -> std::path::PathBuf {
    let file = refined_spec(project);
    run_spec(project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        content.replacen("\nstatus: approved\n", "\nstatus: planned\n", 1),
    )
    .unwrap();
    file
}

fn adjust_with_ids(project: &Project, ids: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command
        .args(["spec", "adjust", "record", "SPEC-001", "Ajuste de teste"])
        .args(["--ids", ids]);
    command
}

#[test]
fn ids_adjust_valid_id_is_recorded() {
    let project = Project::new();
    let file = refined_spec(&project);
    adjust_with_ids(&project, "RF-01").assert().success();
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nadjustments: 2\n"), "{content}");
    assert!(!content.contains("changed_ids:"), "{content}");
}

#[test]
fn ids_adjust_unknown_id_is_refused_without_recording() {
    let project = Project::new();
    let file = refined_spec(&project);
    let before = fs::read_to_string(&file).unwrap();
    let stderr = failure_stderr(&mut adjust_with_ids(&project, "RF-01,RF-99"));
    assert!(
        stderr.contains("IDs inexistentes na spec SPEC-001: RF-99; nenhum ajuste registrado"),
        "{stderr}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn ids_adjust_planned_spec_records_changed_ids_and_returns_to_refined() {
    let project = Project::new();
    let file = planned_spec(&project);
    let output = adjust_with_ids(&project, "RF-02")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("IDs mudados gravados em changed_ids: RF-02"),
        "{stdout}"
    );
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nchanged_ids: [RF-02]\n"), "{content}");
    assert!(content.contains("\nstatus: refined\n"), "{content}");
    assert!(content.contains("\napproved_hash: null\n"), "{content}");
    assert!(status_history(&file).ends_with(" refined"));
}

#[test]
fn ids_adjust_planned_spec_without_ids_is_refused() {
    let project = Project::new();
    let file = planned_spec(&project);
    let before = fs::read_to_string(&file).unwrap();
    let mut command = project.vostok();
    command.args(["spec", "adjust", "record", "SPEC-001", "Ajuste"]);
    let stderr = failure_stderr(&mut command);
    assert!(
        stderr.contains("informe os IDs mudados pelo ajuste em --ids"),
        "{stderr}"
    );
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: planned\n"), "{content}");
    assert_eq!(content, before);
}

#[test]
fn ids_adjust_approved_spec_does_not_record_changed_ids() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    adjust_with_ids(&project, "RF-01").assert().success();
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: refined\n"), "{content}");
    assert!(!content.contains("changed_ids:"), "{content}");
}

#[test]
fn ids_adjust_second_adjust_merges_changed_ids() {
    let project = Project::new();
    let file = planned_spec(&project);
    adjust_with_ids(&project, "RF-02").assert().success();
    adjust_with_ids(&project, "RF-01,RF-02").assert().success();
    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("\nchanged_ids: [RF-02, RF-01]\n"),
        "{content}"
    );
}

#[test]
fn ids_adjust_empty_list_is_refused() {
    let project = Project::new();
    refined_spec(&project);
    let stderr = failure_stderr(&mut adjust_with_ids(&project, " , "));
    assert!(
        stderr.contains("informe ao menos um ID em --ids"),
        "{stderr}"
    );
}

#[test]
fn ids_adjust_planned_spec_validate_is_still_refused() {
    let project = Project::new();
    planned_spec(&project);
    let mut command = project.vostok();
    command.args(["spec", "adjust", "validate", "SPEC-001"]);
    let stderr = failure_stderr(&mut command);
    assert!(stderr.contains("as tarefas já foram criadas"), "{stderr}");
}

fn spec_task(project: &Project, id: &str, status: &str, covers: &str) {
    let dir = project.harness().join("work/tasks/SPEC-001");
    fs::create_dir_all(&dir).unwrap();
    let content = format!(
        "---\nid: {id}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: []\ncovers: [{covers}]\nstatus: {status}\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: 2026-01-01T00:00:00Z\napproved_hash: abc\nattempts: 1\ntests_result: passed\nregression_result: null\nevidence_result: null\n---\n\n# {id}: Tarefa\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n"
    );
    fs::write(dir.join(format!("{id}.md")), content).unwrap();
}

fn changed_spec(project: &Project) -> std::path::PathBuf {
    let file = planned_spec(project);
    adjust_with_ids(project, "RF-02").assert().success();
    file
}

fn spec_task_text(project: &Project, id: &str) -> String {
    fs::read_to_string(
        project
            .harness()
            .join(format!("work/tasks/SPEC-001/{id}.md")),
    )
    .unwrap()
}

fn approve_stdout(project: &Project) -> String {
    let mut command = project.vostok();
    command.args(["spec", "approve", "approve", "SPEC-001"]);
    String::from_utf8(command.assert().success().get_output().stdout.clone()).unwrap()
}

#[test]
fn reapproval_treats_the_tasks_by_status() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-01", "approved", "RF-02");
    spec_task(&project, "TASK-02", "in_progress", "RF-02, CT-01");
    spec_task(&project, "TASK-03", "done", "RF-02");
    spec_task(&project, "TASK-04", "approved", "RF-01");
    spec_task(&project, "TASK-05", "pending", "RF-02");
    let done = spec_task_text(&project, "TASK-03");
    let other = spec_task_text(&project, "TASK-04");
    let stdout = approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: planned\n"), "{content}");
    assert!(content.contains("\nchanged_ids: []\n"), "{content}");
    assert!(!content.contains("\napproved_hash: null\n"), "{content}");
    assert!(status_history(&file).ends_with(" planned"));
    assert!(!project.harness().join("work/plans/SPEC-001.md").exists());
    let first = spec_task_text(&project, "TASK-01");
    assert!(first.contains("\nstatus: pending\n"), "{first}");
    assert!(first.contains("\napproved_hash: null\n"), "{first}");
    let second = spec_task_text(&project, "TASK-02");
    assert!(second.contains("\nstatus: in_progress\n"), "{second}");
    assert!(second.contains("\nadjustments: 1\n"), "{second}");
    assert!(second.contains("spec SPEC-001 ajustada: RF-02"), "{second}");
    assert!(second.contains("| ajuste | in_progress |"), "{second}");
    assert_eq!(spec_task_text(&project, "TASK-03"), done);
    assert_eq!(spec_task_text(&project, "TASK-04"), other);
    for line in [
        "A detalhar de novo (voltaram a 'pending'; skill adjust-task): TASK-01, TASK-05",
        "Ajuste registrado nas tarefas em execução: TASK-02",
        "Concluídas que cobrem os IDs, sem mudança: TASK-03",
    ] {
        assert!(stdout.contains(line), "{stdout}");
    }
}

#[test]
fn reapproval_running_tasks_validating_and_blocked_get_the_adjustment() {
    let project = Project::new();
    changed_spec(&project);
    spec_task(&project, "TASK-01", "validating", "RF-02");
    spec_task(&project, "TASK-02", "blocked", "RF-02");
    approve_stdout(&project);
    for id in ["TASK-01", "TASK-02"] {
        let text = spec_task_text(&project, id);
        assert!(text.contains("\nadjustments: 1\n"), "{text}");
        assert!(text.contains("| ajuste |"), "{text}");
    }
}

#[test]
fn reapproval_without_covering_tasks_changes_none() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-01", "approved", "RF-01");
    let before = spec_task_text(&project, "TASK-01");
    let stdout = approve_stdout(&project);
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("\nstatus: planned\n"));
    assert_eq!(spec_task_text(&project, "TASK-01"), before);
    assert!(
        stdout.contains("Nenhuma tarefa cobre os IDs mudados (RF-02); nenhuma é refeita."),
        "{stdout}"
    );
}

#[test]
fn reapproval_without_tasks_folder_returns_to_planned() {
    let project = Project::new();
    let file = changed_spec(&project);
    let stdout = approve_stdout(&project);
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("\nstatus: planned\n"));
    assert!(
        stdout.contains("Nenhuma tarefa cobre os IDs mudados (RF-02); nenhuma é refeita."),
        "{stdout}"
    );
}

#[test]
fn reopened_cycle_after_three_reapprovals() {
    let project = Project::new();
    changed_spec(&project);
    let first = approve_stdout(&project);
    adjust_with_ids(&project, "RF-02").assert().success();
    let second = approve_stdout(&project);
    adjust_with_ids(&project, "RF-02").assert().success();
    let third = approve_stdout(&project);
    for out in [&first, &second] {
        assert!(!out.contains("## Voltas detectadas"), "{out}");
    }
    assert!(third.contains("Spec SPEC-001 aprovada de novo"), "{third}");
    assert!(third.contains("## Voltas detectadas"), "{third}");
    assert!(
        third.contains("- ciclo-reaberto em portão approve-spec: 3 de 2"),
        "{third}"
    );
    let table = fs::read_to_string(project.harness().join("work/voltas/SPEC-001.md")).unwrap();
    assert!(
        table.contains("| ciclo-reaberto | portão approve-spec |"),
        "{table}"
    );
}

#[test]
fn reapproval_spec_without_changed_ids_goes_to_approved() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: approved\n"), "{content}");
    assert!(!content.contains("changed_ids:"), "{content}");
}

const EXTEND_LINE: &str =
    "IDs que pedem tarefa nova: RF-02; próximo passo: vostok plan extend SPEC-001";

#[test]
fn extend_ids_done_only_is_recorded() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-03", "done", "RF-02");
    let stdout = approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nextend_ids: [RF-02]\n"), "{content}");
    assert!(stdout.contains(EXTEND_LINE), "{stdout}");
}

#[test]
fn extend_ids_pending_task_records_none() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-01", "pending", "RF-02");
    let stdout = approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(!content.contains("extend_ids: [RF"), "{content}");
    assert!(!stdout.contains("vostok plan extend"), "{stdout}");
}

#[test]
fn extend_ids_done_and_running_records_none() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-01", "done", "RF-02");
    spec_task(&project, "TASK-02", "in_progress", "RF-02");
    let stdout = approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(!content.contains("extend_ids: [RF"), "{content}");
    assert!(!stdout.contains("vostok plan extend"), "{stdout}");
}

#[test]
fn extend_ids_uncovered_id_suggests_extend() {
    let project = Project::new();
    let file = changed_spec(&project);
    spec_task(&project, "TASK-01", "approved", "RF-01");
    let stdout = approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(!content.contains("extend_ids: [RF"), "{content}");
    assert!(stdout.contains(EXTEND_LINE), "{stdout}");
}

#[test]
fn extend_ids_merges_with_the_previous_list() {
    let project = Project::new();
    let file = changed_spec(&project);
    let content = fs::read_to_string(&file).unwrap();
    let edited = content.replace(
        "changed_ids: [RF-02]",
        "changed_ids: [RF-02]\nextend_ids: [RF-01]",
    );
    assert_ne!(content, edited);
    fs::write(&file, edited).unwrap();
    spec_task(&project, "TASK-03", "done", "RF-02");
    approve_stdout(&project);
    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("\nextend_ids: [RF-01, RF-02]\n"),
        "{content}"
    );
}

#[test]
fn revisor_ajuste_grava_origem_na_spec() {
    let project = Project::new();
    let file = refined_spec(&project);
    run_spec(
        &project,
        &[
            "adjust",
            "record",
            "SPEC-001",
            "Requisito esclarecido",
            "--revisor",
        ],
    );
    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("| revisor | Requisito esclarecido |"),
        "{content}"
    );
}

// --- Retrato do disco na aprovação (SPEC-068) ---

const RETRATO_ORIGINAL: &str = "[src/novo.ext=ausente, src/velho.ext=existe]";

fn retrato_spec(project: &Project) -> std::path::PathBuf {
    existing(project, &["src/velho.ext"]);
    refined_spec_with(
        project,
        &["AFFECTED_COMPONENTS=| `src/novo.ext` | criar | Motivo. |\\n| `src/velho.ext` | remover | Motivo. |"],
    )
}

fn approved_disk(file: &std::path::Path) -> String {
    let content = fs::read_to_string(file).unwrap();
    content
        .lines()
        .find_map(|line| line.strip_prefix("approved_disk: "))
        .unwrap_or_else(|| panic!("sem approved_disk: {content}"))
        .to_string()
}

fn replace_in(file: &std::path::Path, from: &str, to: &str) {
    let content = fs::read_to_string(file).unwrap();
    assert!(content.contains(from), "sem '{from}': {content}");
    fs::write(file, content.replacen(from, to, 1)).unwrap();
}

fn tarefas_executadas(project: &Project, file: &std::path::Path) {
    replace_in(file, "\nstatus: approved\n", "\nstatus: planned\n");
    fs::create_dir_all(project.harness().join("work/tasks/SPEC-001")).unwrap();
    existing(project, &["src/novo.ext"]);
    fs::remove_file(project.root().join("src/velho.ext")).unwrap();
}

fn sem_retrato(file: &std::path::Path) {
    let content = fs::read_to_string(file).unwrap();
    let kept: Vec<&str> = content
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("approved_disk:"))
        .collect();
    fs::write(file, kept.concat()).unwrap();
}

fn muda_rf01(file: &std::path::Path) {
    replace_in(file, "O sistema deve A.", "O sistema deve A, ajustado.");
}

fn adjust_validate_stderr(project: &Project) -> String {
    failure_stderr(
        project
            .vostok()
            .args(["spec", "adjust", "validate", "SPEC-001"]),
    )
}

/// Spec aprovada cujas tarefas criaram `src/novo.ext` e apagaram `src/velho.ext`, com o RF-01 ajustado.
fn retrato_ajustado(project: &Project) -> std::path::PathBuf {
    let file = retrato_spec(project);
    run_spec(project, &["approve", "approve", "SPEC-001"]);
    tarefas_executadas(project, &file);
    muda_rf01(&file);
    adjust_with_ids(project, "RF-01").assert().success();
    file
}

const VELHO_ROW: &str = "| `src/velho.ext` | remover | Motivo. |";

#[test]
fn retrato_gravado_na_aprovacao() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    assert_eq!(approved_disk(&file), RETRATO_ORIGINAL);
}

#[test]
fn retrato_ajuste_da_spec_em_execucao_e_registrado() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    tarefas_executadas(&project, &file);
    muda_rf01(&file);
    let stdout = stdout_of(&mut adjust_with_ids(&project, "RF-01"));
    assert!(stdout.contains("Ajuste 2 registrado"), "{stdout}");
    assert_eq!(approved_disk(&file), RETRATO_ORIGINAL);
}

#[test]
fn retrato_registro_manual_e_validacao_aceitam() {
    let project = Project::new();
    let file = retrato_ajustado(&project);
    replace_in(&file, "Objetivo.", "Objetivo editado à mão.");
    let stdout = stdout_of(
        project
            .vostok()
            .args(["spec", "adjust", "record-manual", "SPEC-001"]),
    );
    assert!(!stdout.contains("Problemas de validação"), "{stdout}");
    run_spec(&project, &["adjust", "validate", "SPEC-001"]);
    assert_eq!(approved_disk(&file), RETRATO_ORIGINAL);
}

#[test]
fn retrato_reaprovacao_sem_impedimento() {
    let project = Project::new();
    retrato_ajustado(&project);
    let stdout = stdout_of(
        project
            .vostok()
            .args(["spec", "approve", "validate", "SPEC-001"]),
    );
    assert!(stdout.contains("pode ser aprovada"), "{stdout}");
}

#[test]
fn retrato_componente_novo_continua_conferido() {
    let project = Project::new();
    let file = retrato_ajustado(&project);
    existing(&project, &["src/existente.ext"]);
    replace_in(
        &file,
        VELHO_ROW,
        &format!(
            "{VELHO_ROW}\n{}",
            component_row("src/existente.ext", "criar")
        ),
    );
    let stderr = adjust_validate_stderr(&project);
    assert!(
        stderr.contains("'src/existente.ext' já existe; use a ação 'alterar'"),
        "{stderr}"
    );
    assert!(!stderr.contains("'src/novo.ext' já existe"), "{stderr}");
}

#[test]
fn retrato_reaprovacao_com_ids_mantem_as_entradas() {
    let project = Project::new();
    let file = retrato_ajustado(&project);
    existing(&project, &["src/outro.ext"]);
    replace_in(
        &file,
        VELHO_ROW,
        &format!("{VELHO_ROW}\n{}", component_row("src/outro.ext", "alterar")),
    );
    run_spec(&project, &["adjust", "record-manual", "SPEC-001"]);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\nstatus: planned\n"), "{content}");
    assert_eq!(
        approved_disk(&file),
        "[src/novo.ext=ausente, src/velho.ext=existe, src/outro.ext=existe]"
    );
}

#[test]
fn retrato_nova_aprovacao_sem_tarefas_mantem_as_entradas() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    existing(&project, &["src/novo.ext", "src/outro.ext"]);
    replace_in(&file, VELHO_ROW, &component_row("src/outro.ext", "alterar"));
    run_spec(
        &project,
        &["adjust", "record", "SPEC-001", "Componente trocado"],
    );
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    assert_eq!(
        approved_disk(&file),
        "[src/novo.ext=ausente, src/velho.ext=existe, src/outro.ext=existe]"
    );
}

#[test]
fn retrato_spec_antiga_com_tarefas_aceita_o_ajuste() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    sem_retrato(&file);
    tarefas_executadas(&project, &file);
    muda_rf01(&file);
    adjust_with_ids(&project, "RF-01").assert().success();
    let content = fs::read_to_string(&file).unwrap();
    assert!(!content.contains("approved_disk:"), "{content}");
}

#[test]
fn retrato_spec_antiga_sem_tarefas_confere_o_disco() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    sem_retrato(&file);
    existing(&project, &["src/novo.ext"]);
    let stderr = adjust_validate_stderr(&project);
    assert!(
        stderr.contains("'src/novo.ext' já existe; use a ação 'alterar'"),
        "{stderr}"
    );
}

#[test]
fn retrato_spec_antiga_ajustada_duas_vezes() {
    let project = Project::new();
    let file = retrato_spec(&project);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    sem_retrato(&file);
    tarefas_executadas(&project, &file);
    muda_rf01(&file);
    adjust_with_ids(&project, "RF-01").assert().success();
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    assert_eq!(approved_disk(&file), RETRATO_ORIGINAL);
    replace_in(&file, "O sistema deve B.", "O sistema deve B, ajustado.");
    adjust_with_ids(&project, "RF-02").assert().success();
}

#[test]
fn retrato_acao_trocada_confere_o_retrato() {
    let project = Project::new();
    let file = retrato_ajustado(&project);
    replace_in(
        &file,
        "| `src/novo.ext` | criar |",
        "| `src/novo.ext` | remover |",
    );
    let stderr = adjust_validate_stderr(&project);
    assert!(stderr.contains("'src/novo.ext' não existe em"), "{stderr}");
}

#[test]
fn retrato_spec_sem_componentes_grava_lista_vazia() {
    let project = Project::new();
    let file = retrato_spec(&project);
    replace_in(
        &file,
        &format!("{}\n{VELHO_ROW}", component_row("src/novo.ext", "criar")),
        "| - | - | - |",
    );
    run_spec(&project, &["adjust", "record-manual", "SPEC-001"]);
    run_spec(&project, &["approve", "approve", "SPEC-001"]);
    assert_eq!(approved_disk(&file), "[]");
}

// --- Campo parent (SPEC-098) ---

/// Põe o campo `parent` no front-matter, logo antes do `status`.
fn set_parent(file: &std::path::Path, parent: &str) {
    replace_in(file, "\nstatus: ", &format!("\nparent: {parent}\nstatus: "));
}

fn new_project(project: &Project) {
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
}

#[test]
fn parent_missing_project_is_refused() {
    let project = Project::new();
    let file = refined_spec(&project);
    set_parent(&file, "PRJ-999");
    let stderr = validate_stderr(&project);
    assert!(
        stderr.contains("o campo 'parent' aponta para PRJ-999, que não existe"),
        "{stderr}"
    );
}

#[test]
fn parent_of_the_wrong_level_is_refused() {
    let project = Project::new();
    let file = refined_spec(&project);
    set_parent(&file, "SPEC-001");
    let stderr = validate_stderr(&project);
    assert!(
        stderr.contains("o campo 'parent' aponta para SPEC-001, do nível 'spec'; o pai de uma spec precisa ser do nível 'project'"),
        "{stderr}"
    );
}

#[test]
fn parent_with_an_unknown_prefix_is_refused() {
    let project = Project::new();
    let file = refined_spec(&project);
    set_parent(&file, "EPIC-001");
    let stderr = validate_stderr(&project);
    assert!(
        stderr.contains("o campo 'parent' aponta para EPIC-001, de nível desconhecido; o pai de uma spec precisa ser do nível 'project'"),
        "{stderr}"
    );
}

#[test]
fn parent_existing_project_is_accepted() {
    let project = Project::new();
    let file = refined_spec(&project);
    new_project(&project);
    set_parent(&file, "PRJ-001");
    let output = project
        .vostok()
        .args(["spec", "validate", "SPEC-001"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&output.get_output().stdout).to_string();
    assert!(stdout.contains("Spec refinada SPEC-001 válida"), "{stdout}");
}

#[test]
fn parent_follows_the_hierarchy_file() {
    let project = Project::new();
    let file = refined_spec(&project);
    new_project(&project);
    replace_in(
        &project.harness().join("config/hierarchy.yml"),
        "prefix: PRJ",
        "prefix: PRO",
    );
    set_parent(&file, "PRJ-001");
    let stderr = validate_stderr(&project);
    assert!(stderr.contains("de nível desconhecido"), "{stderr}");
}

#[test]
fn parent_is_kept_from_the_draft_on_refine() {
    let project = Project::new();
    run_spec(&project, &["new", "Exemplo"]);
    set_parent(
        &project
            .harness()
            .join("work/specs/draft/SPEC-001-exemplo.md"),
        "PRJ-001",
    );
    run_spec(&project, &["refine", "SPEC-001", "improvement"]);
    let refined = fs::read_to_string(
        project
            .harness()
            .join("work/specs/refined/SPEC-001-exemplo.md"),
    )
    .unwrap();
    assert!(refined.contains("\nparent: PRJ-001\n"), "{refined}");
}

#[test]
fn parent_absent_keeps_the_validation_unchanged() {
    let project = Project::new();
    let file = refined_spec(&project);
    let output = project
        .vostok()
        .args(["spec", "validate", "SPEC-001"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&output.get_output().stdout).to_string();
    assert!(stdout.contains("Spec refinada SPEC-001 válida"), "{stdout}");
    assert!(!fs::read_to_string(&file).unwrap().contains("parent:"));
}
