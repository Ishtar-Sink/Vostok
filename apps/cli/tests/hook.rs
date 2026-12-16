//! Hooks das ferramentas de agente (SPEC-050).

mod common;

use std::fs;

use common::Project;
use vostok::commands::loops::{self, Counters, Observation, Scope, Signal, Target, LAST_GATE_KEY};
use vostok::harness::Harness;

fn run_session_start(project: &Project) -> (String, String) {
    let output = project
        .vostok()
        .args(["hook", "session-start"])
        .assert()
        .success()
        .get_output()
        .clone();
    (
        String::from_utf8(output.stdout).expect("stdout em UTF-8"),
        String::from_utf8(output.stderr).expect("stderr em UTF-8"),
    )
}

fn session_start(project: &Project) -> String {
    run_session_start(project).0
}

fn position(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("falta '{needle}' em:\n{text}"))
}

fn write_security(project: &Project, content: &str) {
    let path = project.harness().join("rules/project/security.md");
    fs::create_dir_all(path.parent().unwrap()).expect("criar rules/project");
    fs::write(path, content).expect("gravar security.md");
}

#[test]
fn session_start_prints_the_short_core() {
    let project = Project::new();
    let output = session_start(&project);
    assert!(output.starts_with("# Núcleo do contexto obrigatório do harness\n"));
    assert!(output.contains("--- arquivo: rules/agent/boundaries.md ---"));
    assert!(output.contains("Rode agora `vostok context load`"));
    assert!(!output.contains("--- arquivo: templates/responses/"));
    assert!(!output.contains("--- arquivo: personas/"));
    assert!(!output.contains("skill-catalog.md"));
}

#[test]
fn session_start_includes_the_project_security_rules() {
    let project = Project::new();
    write_security(&project, "# Segurança\n\n[project/security-01]: Teste.\n");
    let output = session_start(&project);
    let boundaries = position(&output, "--- arquivo: rules/agent/boundaries.md ---");
    let security = position(&output, "--- arquivo: rules/project/security.md ---");
    let rule = position(&output, "[project/security-01]: Teste.");
    let next = position(&output, "Rode agora `vostok context load`");
    assert!(boundaries < security && security < rule && rule < next);
}

#[test]
fn session_start_without_security_rules_has_no_warning() {
    let project = Project::new();
    let path = project.harness().join("rules/project/security.md");
    let _ = fs::remove_file(path);
    let (output, stderr) = run_session_start(&project);
    assert!(!output.contains("rules/project/security.md"));
    assert_eq!(stderr, "");
}

#[test]
fn session_start_fits_the_claude_code_limit() {
    let project = Project::new();
    let output = session_start(&project);
    assert!(
        output.chars().count() < 10_000,
        "{} caracteres",
        output.chars().count()
    );
}

#[test]
fn session_start_warns_when_over_the_limit() {
    let project = Project::new();
    write_security(&project, &"é".repeat(10_000));
    let (output, stderr) = run_session_start(&project);
    let warning = stderr.trim_end();
    assert!(
        warning.starts_with("Aviso: o núcleo tem "),
        "stderr: {stderr}"
    );
    assert!(warning.ends_with(
        " caracteres, acima do limite de 10.000 do hook; rode `vostok context load` agora."
    ));
    let count: usize = warning["Aviso: o núcleo tem ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .expect("número de caracteres");
    assert!(count >= 10_000);
    assert!(output.trim_end().ends_with(warning));
}

#[test]
fn session_start_leaves_context_load_unchanged() {
    let project = Project::new();
    let output = project
        .vostok()
        .args(["context", "load"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("--- arquivo: context/glossario.md ---"));
    assert!(output.contains("# Contexto obrigatório do harness"));
}

fn run_pre_bash(project: &Project, stdin: &str) -> std::process::Output {
    project
        .vostok()
        .args(["hook", "pre-bash"])
        .write_stdin(stdin.to_string())
        .output()
        .expect("rodar vostok hook pre-bash")
}

fn pre_bash(project: &Project, command: &str) -> std::process::Output {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command}
    });
    run_pre_bash(project, &input.to_string())
}

fn assert_denied(project: &Project, command: &str, reason_part: &str) {
    let output = pre_bash(project, command);
    assert_eq!(output.status.code(), Some(0), "comando: {command}");
    let stdout = String::from_utf8(output.stdout).expect("stdout em UTF-8");
    let value: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("stdout sem JSON para '{command}' ({error}): {stdout}"));
    let specific = &value["hookSpecificOutput"];
    assert_eq!(
        specific["hookEventName"], "PreToolUse",
        "comando: {command}"
    );
    assert_eq!(specific["permissionDecision"], "deny", "comando: {command}");
    let reason = specific["permissionDecisionReason"]
        .as_str()
        .unwrap_or_else(|| panic!("sem motivo para '{command}': {stdout}"));
    assert!(
        reason.contains(reason_part),
        "motivo de '{command}' sem '{reason_part}': {reason}"
    );
}

fn assert_silent(output: std::process::Output, label: &str) {
    assert_eq!(output.status.code(), Some(0), "entrada: {label}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "",
        "entrada: {label}"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "entrada: {label}"
    );
}

fn assert_allowed(project: &Project, command: &str) {
    assert_silent(pre_bash(project, command), command);
}

#[test]
fn pre_bash_denies_a_redirected_load() {
    let project = Project::new();
    for command in [
        "vostok context load > /dev/null",
        "vostok context load >> ctx.txt",
        "vostok context load &> /dev/null",
        "vostok context load 1>/tmp/x",
        "vostok context load 2>/dev/null",
    ] {
        assert_denied(&project, command, "redirecionada");
    }
}

#[test]
fn pre_bash_denies_a_piped_load() {
    let project = Project::new();
    for command in [
        "vostok context load | head",
        "vostok context load | grep regra",
        "vostok context load |& tail",
        "{ vostok context load; } | head -5",
    ] {
        assert_denied(&project, command, "pipe");
    }
}

#[test]
fn pre_bash_denies_a_captured_load() {
    let project = Project::new();
    for command in [
        "x=$(vostok context load)",
        "x=`vostok context load`",
        "echo \"$(vostok context load)\"",
        "diff <(vostok context load) a.txt",
    ] {
        assert_denied(&project, command, "capturada");
    }
}

#[test]
fn pre_bash_denies_a_skill_load_with_a_pipe() {
    let project = Project::new();
    assert_denied(
        &project,
        "vostok context load --skill refine-spec --persona planejador | head",
        "pipe",
    );
}

#[test]
fn pre_bash_reason_tells_how_to_load() {
    let project = Project::new();
    assert_denied(
        &project,
        "vostok context load | head",
        "`vostok context load`",
    );
    assert_denied(
        &project,
        "vostok context load | head",
        "sem redirecionamento, pipe ou captura",
    );
}

#[test]
fn pre_bash_allows_a_plain_load() {
    let project = Project::new();
    for command in [
        "vostok context load",
        "vostok context load --skill approve-plan --persona arquiteto",
        "vostok context load 2>&1",
        "cd /tmp && vostok context load",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_allows_other_commands() {
    let project = Project::new();
    for command in [
        "ls | head",
        "cargo test 2>&1 | tail",
        "vostok task status SPEC-001 > s.txt",
        "x=$(vostok spec list)",
        "vostok context load; ls | wc -l",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_allows_the_load_quoted_as_text() {
    let project = Project::new();
    for command in [
        "echo 'vostok context load | head'",
        "git log --grep \"vostok context load > x\"",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_allows_unknown_input() {
    let project = Project::new();
    for input in [
        "",
        "não é json",
        r#"{"tool_name": "Edit", "tool_input": {}}"#,
        r#"{"tool_name": "Bash"}"#,
    ] {
        assert_silent(run_pre_bash(&project, input), input);
    }
}

// --- Trava da configuração (SPEC-092) ---

fn run_pre_edit(project: &Project, stdin: &str) -> std::process::Output {
    project
        .vostok()
        .args(["hook", "pre-edit"])
        .write_stdin(stdin.to_string())
        .output()
        .expect("rodar vostok hook pre-edit")
}

fn pre_edit(project: &Project, tool: &str, input: serde_json::Value) -> std::process::Output {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "cwd": project.root(),
        "tool_name": tool,
        "tool_input": input
    });
    run_pre_edit(project, &input.to_string())
}

fn denial(output: std::process::Output) -> String {
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("stdout em UTF-8");
    let value: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("stdout sem JSON ({error}): {stdout}"));
    let specific = &value["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny", "{stdout}");
    specific["permissionDecisionReason"]
        .as_str()
        .unwrap_or_else(|| panic!("sem motivo: {stdout}"))
        .to_string()
}

fn config_path(project: &Project, file: &str) -> String {
    project
        .root()
        .join("vostok/config")
        .join(file)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn pre_edit_denies_an_edit_of_one_key_with_the_field() {
    let project = Project::new();
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({
            "file_path": config_path(&project, "autonomy.yml"),
            "old_string": "max_decisions: 0",
            "new_string": "max_decisions: 5"
        }),
    ));
    assert_eq!(
        reason,
        "Recusado pelo harness: a configuração do harness só muda pelo painel. Abra o painel \
         (vostok painel) em Configurações › Condução › Limite de decisões \
         (/configuracoes#autonomy.max_decisions)."
    );
}

#[test]
fn pre_edit_finds_the_key_of_a_value_or_list_item() {
    let project = Project::new();
    let path = config_path(&project, "tasks.yml");
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({"file_path": path, "old_string": "  - panicked", "new_string": "x"}),
    ));
    assert!(reason.contains("Configurações › Execução › "), "{reason}");
    assert!(
        reason.contains("(/configuracoes#tasks.regression_alert)"),
        "{reason}"
    );
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({"file_path": path, "old_string": "  prefix: TASK", "new_string": "x"}),
    ));
    assert!(
        reason.contains("(/configuracoes#tasks.id.prefix)"),
        "{reason}"
    );
}

#[test]
fn pre_edit_points_to_the_group_when_it_touches_many_keys() {
    let project = Project::new();
    let path = config_path(&project, "autonomy.yml");
    let content = fs::read_to_string(&path).expect("ler autonomy.yml");
    let start = content
        .find("evidence_review: usuario")
        .expect("evidence_review");
    let end = content.find("max_decisions: 0").expect("max_decisions") + "max_decisions: 0".len();
    let group = "Configurações › Condução (/configuracoes#autonomy).";
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({
            "file_path": path,
            "old_string": &content[start..end],
            "new_string": "x"
        }),
    ));
    assert!(reason.contains(group), "{reason}");
    let reason = denial(pre_edit(
        &project,
        "Write",
        serde_json::json!({"file_path": path, "content": "checks: {}\n"}),
    ));
    assert!(reason.contains(group), "{reason}");
    let reason = denial(pre_edit(
        &project,
        "MultiEdit",
        serde_json::json!({"file_path": path, "edits": [
            {"old_string": "max_decisions: 0", "new_string": "max_decisions: 1"},
            {"old_string": "evidence_review: usuario", "new_string": "evidence_review: coordenador"}
        ]}),
    ));
    assert!(reason.contains(group), "{reason}");
}

#[test]
fn pre_edit_points_to_the_group_when_the_text_is_not_found() {
    let project = Project::new();
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({
            "file_path": config_path(&project, "tasks.yml"),
            "old_string": "nao existe no arquivo",
            "new_string": "x"
        }),
    ));
    assert!(reason.contains("(/configuracoes#tasks)."), "{reason}");
}

#[test]
fn pre_edit_denies_any_file_of_the_config_folder() {
    let project = Project::new();
    let reason = denial(pre_edit(
        &project,
        "Write",
        serde_json::json!({"file_path": config_path(&project, "novo.yml"), "content": "a: 1\n"}),
    ));
    assert!(
        reason.contains("Configurações (/configuracoes)."),
        "{reason}"
    );
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({
            "file_path": "vostok/config/tasks.yml",
            "old_string": "nao existe no arquivo",
            "new_string": "x"
        }),
    ));
    assert!(reason.contains("(/configuracoes#tasks)."), "{reason}");
}

#[test]
fn pre_edit_allows_files_outside_the_config_folder() {
    let project = Project::new();
    for path in [
        "packages/harness/config/tasks.yml",
        "vostok/work/specs/x.md",
        "vostok/configuracao.md",
        "README.md",
    ] {
        let full = project.root().join(path).to_string_lossy().into_owned();
        assert_silent(
            pre_edit(
                &project,
                "Edit",
                serde_json::json!({"file_path": full, "old_string": "a", "new_string": "b"}),
            ),
            path,
        );
    }
}

#[test]
fn pre_edit_allows_unknown_input() {
    let project = Project::new();
    for input in [
        "",
        "não é json",
        r#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#,
        r#"{"tool_name": "Edit"}"#,
        r#"{"tool_name": "Edit", "tool_input": {}}"#,
    ] {
        assert_silent(run_pre_edit(&project, input), input);
    }
}

#[test]
fn pre_bash_config_denies_writes_with_the_group() {
    let project = Project::new();
    let file = "vostok/config/tasks.yml";
    for command in [
        format!("sed -i 's/a/b/' {file}"),
        format!("sed -i.bak -e 's/a/b/' {file}"),
        format!("echo x > {file}"),
        format!("echo x >> {file}"),
        format!("printf x | tee {file}"),
        format!("tee -a {file} < /dev/null"),
        format!("cp /tmp/x {file}"),
        format!("mv {file} /tmp/x"),
        format!("rm {file}"),
        format!("rm -f ./{file}"),
        "cd vostok && sed -i 's/a/b/' config/tasks.yml".to_string(),
    ] {
        assert_denied(
            &project,
            &command,
            "Configurações › Pastas e formato (/configuracoes#tasks).",
        );
    }
}

#[test]
fn pre_bash_config_allows_reads() {
    let project = Project::new();
    for command in [
        "cat vostok/config/tasks.yml",
        "grep -n max vostok/config/tasks.yml",
        "cp vostok/config/tasks.yml /tmp/copia.yml",
        "sed -n 1,5p vostok/config/tasks.yml",
        "echo vostok/config/tasks.yml > /tmp/nome.txt",
        "diff vostok/config/tasks.yml packages/harness/config/tasks.yml",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_config_allows_the_harness_source() {
    let project = Project::new();
    for command in [
        "sed -i 's/a/b/' packages/harness/config/tasks.yml",
        "rm packages/harness/config/x.yml",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_config_keeps_the_load_rule() {
    let project = Project::new();
    assert_denied(&project, "vostok context load | head", "pipe");
}

#[test]
fn pre_edit_theme_key_points_to_the_theme_group() {
    let project = Project::new();
    let path = config_path(&project, "documents.yml");
    for (old, expected) in [
        (
            "  bg: \"#f3f0fa\"",
            "Configurações › Documentos finais › Cores do tema claro (/configuracoes#documents.light).",
        ),
        (
            "  primary: \"\"",
            "Configurações › Documentos finais › Cor principal (/configuracoes#documents.brand.primary).",
        ),
    ] {
        let reason = denial(pre_edit(
            &project,
            "Edit",
            serde_json::json!({"file_path": path, "old_string": old, "new_string": "x"}),
        ));
        assert!(reason.contains(expected), "{reason}");
    }
}

#[test]
fn pre_edit_theme_whole_documents_file_points_to_documents() {
    let project = Project::new();
    let path = config_path(&project, "documents.yml");
    let reason = denial(pre_edit(
        &project,
        "Write",
        serde_json::json!({"file_path": path, "content": "embed_max_mb: 5\n"}),
    ));
    assert!(
        reason.contains("Configurações › Documentos finais (/configuracoes#documents)."),
        "{reason}"
    );
    let reason = denial(pre_edit(
        &project,
        "Edit",
        serde_json::json!({"file_path": path, "old_string": "embed_max_mb: 10", "new_string": "x"}),
    ));
    assert!(
        reason.contains(
            "Configurações › Documentos finais › Embutir até (/configuracoes#documents.embed_max_mb)."
        ),
        "{reason}"
    );
}

fn harness(project: &Project) -> Harness {
    Harness::locate(project.root()).unwrap()
}

fn voltas(project: &Project, name: &str) -> String {
    fs::read_to_string(project.harness().join(format!("work/voltas/{name}.md"))).unwrap_or_default()
}

fn reason_of(project: &Project, command: &str) -> String {
    let output = pre_bash(project, command);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout com o JSON do hook");
    value["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn session_start_from(project: &Project, source: &str) -> String {
    let input = serde_json::json!({
        "session_id": "s",
        "hook_event_name": "SessionStart",
        "source": source
    });
    let output = project
        .vostok()
        .args(["hook", "session-start"])
        .write_stdin(input.to_string())
        .assert()
        .success()
        .get_output()
        .clone();
    String::from_utf8(output.stdout).expect("stdout em UTF-8")
}

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{id}-x.md")),
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
}

fn grant(project: &Project, id: &str, ate: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", ate, "--motivo", "conduza",
        ])
        .assert()
        .success();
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
}

#[test]
fn pre_bash_allows_the_load_inside_a_heredoc_body() {
    let project = Project::new();
    for command in [
        "cat <<'EOF' > nota.md\nvostok context load | head\nEOF",
        "cat <<EOF\nvostok context load | head\nEOF\necho fim",
        "cat <<-\"FIM\"\n\tvostok context load > x\n\tFIM",
        "cat <<'EOF'\nfix: vostok context load | head\nEOF",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_allows_the_load_inside_quotes_across_lines() {
    let project = Project::new();
    for command in [
        "git log --grep \"linha 1\n\nvostok context load | head\"",
        "echo 'a\nvostok context load > x\nb'",
    ] {
        assert_allowed(&project, command);
    }
}

#[test]
fn pre_bash_denies_the_real_load_beside_a_heredoc() {
    let project = Project::new();
    assert_denied(
        &project,
        "cat <<'EOF' > nota.md\nvostok context load | head\nEOF\nvostok context load | head",
        "pipe",
    );
    assert_denied(
        &project,
        "vostok context load | head\ncat <<'EOF'\ntexto\nEOF",
        "pipe",
    );
    assert_denied(
        &project,
        "cat <<EOF\nx\nEOF\nvostok context load > y",
        "redirecionada",
    );
}

#[test]
fn pre_bash_denies_a_load_captured_inside_an_unquoted_heredoc() {
    let project = Project::new();
    assert_denied(
        &project,
        "cat <<EOF\n$(vostok context load)\nEOF",
        "capturada",
    );
    assert_allowed(&project, "cat <<'EOF'\n$(vostok context load)\nEOF");
}

#[test]
fn pre_bash_refusal_records_a_hook_loop_in_harness() {
    let project = Project::new();
    let command = "vostok context load | head";
    for _ in 0..2 {
        let reason = reason_of(&project, command);
        assert!(!reason.contains("## Voltas detectadas"), "{reason}");
    }
    assert_eq!(voltas(&project, "harness"), "");
    let reason = reason_of(&project, command);
    assert!(reason.contains("## Voltas detectadas"), "{reason}");
    assert!(
        reason.contains("- recusa-hook em regra context-load: 3 de 2"),
        "{reason}"
    );
    let text = voltas(&project, "harness");
    assert!(text.contains("# Voltas: harness"), "{text}");
    assert!(
        text.contains("| recusa-hook | regra context-load |"),
        "{text}"
    );
    assert!(text.contains("| 3 | 2 | não |"), "{text}");
}

#[test]
fn pre_bash_refusal_records_the_loop_in_the_cited_spec() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "approved");
    for _ in 0..3 {
        reason_of(&project, "echo SPEC-001; vostok context load | head");
    }
    let text = voltas(&project, "SPEC-001");
    assert!(
        text.contains("| recusa-hook | regra context-load |"),
        "{text}"
    );
    assert_eq!(voltas(&project, "harness"), "");
    for _ in 0..3 {
        reason_of(&project, "echo SPEC-777; vostok context load | head");
    }
    let text = voltas(&project, "harness");
    assert!(
        text.contains("| recusa-hook | regra context-load |"),
        "{text}"
    );
}

#[test]
fn pre_bash_refusal_counts_each_rule_apart() {
    let project = Project::new();
    for _ in 0..2 {
        for command in [
            "vostok context load | head",
            "echo x > vostok/config/tasks.yml",
        ] {
            let reason = reason_of(&project, command);
            assert!(!reason.contains("## Voltas detectadas"), "{reason}");
        }
    }
    assert_eq!(voltas(&project, "harness"), "");
    let output = pre_bash(&project, "echo x > vostok/config/tasks.yml");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["hookSpecificOutput"]["permissionDecision"], "deny");
    let reason = value["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        reason.contains("- recusa-hook em regra config-harness: 3 de 2"),
        "{reason}"
    );
}

#[test]
fn pre_bash_allowed_command_records_nothing() {
    let project = Project::new();
    for _ in 0..10 {
        assert_allowed(&project, "vostok context load");
    }
    assert!(!project.harness().join("vostok/.state/loops").exists());
    assert!(!project.root().join("vostok/.state/loops").exists());
}

#[test]
fn session_start_after_compaction_shows_where_you_were() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "approved");
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "in_progress");
    write_task(&project, "SPEC-001", "TASK-02", "queued");
    write_task(&project, "SPEC-001", "TASK-03", "awaiting_review");
    write_task(&project, "SPEC-001", "TASK-04", "executed");
    write_task(&project, "SPEC-001", "TASK-05", "done");
    write_spec(&project, "refined", "SPEC-002", "planned");
    write_task(&project, "SPEC-002", "TASK-01", "in_progress");
    let harness = harness(&project);
    let scope = Scope::Spec("SPEC-001".into());
    let mut counters = Counters::open(&harness, &scope);
    counters.set_text(LAST_GATE_KEY, "approve-task SPEC-001 TASK-02");
    counters.save();
    loops::observe(
        &harness,
        &scope,
        Observation {
            signal: Signal::TaskAdjustments,
            target: Target::Task("TASK-01".into()),
            signature: "abc123".into(),
            count: 5,
            detail: String::new(),
        },
    );
    let text = session_start_from(&project, "compact");
    let mut at = position(&text, "Rode agora `vostok context load`");
    for needle in [
        "## Onde você estava",
        "### SPEC-001",
        "- Aval: ativo até implemented, desde ",
        "- Último portão: approve-task SPEC-001 TASK-02",
        "- Tarefas in_progress: TASK-01",
        "- Tarefas queued: TASK-02",
        "- Tarefas awaiting_review: TASK-03",
        "- Tarefas executed: TASK-04",
        "- Voltas abertas:",
        "  - ajustes-tarefa em TASK-01: 5 de 4",
        "### SPEC-002",
    ] {
        let found = text[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("falta '{needle}' depois da posição {at} em:\n{text}"));
        at += found + needle.len();
    }
    let second = &text[position(&text, "### SPEC-002")..];
    assert!(second.contains("- Aval: nenhum ativo."), "{second}");
    assert!(
        second.contains("- Tarefas in_progress: TASK-01"),
        "{second}"
    );
    assert!(!text.contains("TASK-05"), "{text}");
}

#[test]
fn session_start_after_compaction_without_work_says_so() {
    let project = Project::new();
    let text = session_start_from(&project, "compact");
    assert!(text.contains("## Onde você estava"), "{text}");
    assert!(
        text.contains(
            "Nenhum trabalho em andamento: nenhuma spec com aval ativo nem tarefa em execução, \
             na fila, aguardando revisão ou executada."
        ),
        "{text}"
    );
}

#[test]
fn session_start_outside_compaction_has_no_where_section() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "approved");
    grant(&project, "SPEC-001", "implemented");
    write_task(&project, "SPEC-001", "TASK-01", "in_progress");
    for source in ["startup", "resume", "clear"] {
        let text = session_start_from(&project, source);
        assert!(!text.contains("## Onde você estava"), "{source}: {text}");
    }
    assert!(!session_start(&project).contains("## Onde você estava"));
}
