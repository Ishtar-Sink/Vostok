//! Finalização e progresso do projeto com tarefas canceladas (SPEC-119, TASK-04).

mod common;

use std::fs;

use common::{failure_stderr, finalize_light::full_project, Project};

const SPEC: &str = "---\nid: SPEC-001\ntitle: Exemplo\nstatus: implemented\ntype: feature\n---\n\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Cobrar o pedido |\n| RF-02 | Emitir o recibo |\n| RF-03 | Registrar o pagamento |\n";

fn write_task(project: &Project, id: &str, status: &str, covers: &str, extra: &str) {
    let dir = project.harness().join("work/tasks/SPEC-001").join(id);
    fs::create_dir_all(&dir).expect("pasta da tarefa");
    fs::write(
        dir.join("estado.yml"),
        format!(
            "id: {id}\nspec: SPEC-001\ntitle: \"Tarefa {id}\"\nstatus: {status}\nwave: 1\ncovers: [{covers}]\n{extra}"
        ),
    )
    .expect("gravar o estado");
    let evidence = if status == "cancelled" {
        "### Evidências\n\n- `saida.txt` (automática): `echo ok`\n"
    } else {
        "### Evidências\n\nNão se aplica.\n"
    };
    fs::write(dir.join("verificacao.md"), evidence).expect("gravar a verificação");
    if status == "done" {
        fs::write(
            dir.join("registro.md"),
            "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-12-01 | conclusão | done | ok |\n",
        )
        .expect("gravar o registro");
    }
}

fn ct10(project: &Project, second_status: &str) {
    let refined = project.harness().join("work/specs/refined");
    fs::create_dir_all(&refined).expect("pasta das specs");
    fs::write(refined.join("SPEC-001-exemplo.md"), SPEC).expect("gravar a spec");
    write_task(project, "TASK-01", "done", "RF-01, RF-03", "");
    write_task(
        project,
        "TASK-02",
        second_status,
        "RF-02, CT-02, RF-03",
        "cancelled_at: 2026-12-09T10:00:00Z\ncancel_reason: \"Serviço externo indisponível\"\n",
    );
}

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn fill_variables(content: &str) -> String {
    let mut out = String::new();
    for line in content.lines() {
        if let Some(start) = line.find("#{") {
            let name = &line[start + 2..line.find('}').unwrap()];
            out.push_str(match name {
                "EXEC_NUMBERS" => "- **2** tarefas concluídas",
                "EXEC_VALUE_INDICATOR" => "Não se aplica.",
                "TECH_NUMBERS" => "Não se aplica.",
                "TECH_OPERATION" => "1. Rodar `vostok finalize build`.",
                "TECH_CODE_MAP" => "| Caminho | Papel | Testes |\n|---|---|---|\n| `src/novo.rs` | novo | `novo_` |",
                "EVIDENCE_COVERAGE" => "| ID | O que foi verificado | Evidência |\n|---|---|---|\n| RF-01 | cobrança | TASK-01 / saida.txt |\n| RF-02 | recibo | TASK-01 / saida.txt |\n| RF-03 | pagamento | TASK-01 / saida.txt |",
                _ => "Texto.",
            });
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[test]
fn cancelled_finalize_sources_accept_done_and_cancelled() {
    let project = full_project();
    ct10(&project, "cancelled");
    let out = stdout_of(project.vostok().args(["finalize", "sources", "SPEC-001"]));
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.contains(&"## Tarefas canceladas"), "{out}");
    assert!(
        lines.contains(&"- TASK-02: Tarefa TASK-02 — motivo: Serviço externo indisponível"),
        "{out}"
    );
    assert!(
        lines.contains(&"IDs sem entrega por cancelamento: RF-02, CT-02."),
        "{out}"
    );
    for line in lines.iter().filter(|l| l.starts_with("IDs sem entrega")) {
        assert!(!line.contains("RF-03"), "{line}");
    }
}

#[test]
fn cancelled_finalize_pending_task_is_still_refused() {
    let project = full_project();
    ct10(&project, "pending");
    let err = failure_stderr(project.vostok().args(["finalize", "sources", "SPEC-001"]));
    assert!(
        err.contains("TASK-02: status 'pending', não 'done'"),
        "{err}"
    );
}

#[test]
fn cancelled_finalize_build_lists_the_cancelled_task_in_the_documents() {
    let project = full_project();
    ct10(&project, "cancelled");
    project
        .vostok()
        .args(["finalize", "create", "SPEC-001"])
        .assert()
        .success();
    let dir = project.harness().join("work/finalize/SPEC-001");
    let content_path = dir.join("content.md");
    let content = fs::read_to_string(&content_path).expect("ler o conteúdo");
    assert!(!content.contains("TASK-02 / EV-01"), "{content}");
    fs::write(&content_path, fill_variables(&content)).expect("gravar o conteúdo");
    let output = project
        .vostok()
        .args(["finalize", "build", "SPEC-001"])
        .output()
        .expect("rodar o build");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let technical = fs::read_to_string(dir.join("tecnico.html")).expect("tecnico.html");
    assert!(technical.contains("Tarefas canceladas"), "{technical}");
    assert!(technical.contains("Serviço externo indisponível"));
    assert!(technical.contains("IDs sem entrega por cancelamento: RF-02, CT-02."));
    let executive = fs::read_to_string(dir.join("executivo.html")).expect("executivo.html");
    assert!(executive.contains("1 cancelada"), "{executive}");
    assert!(executive.contains("Sem entrega por cancelamento: RF-02, CT-02"));
}

#[test]
fn cancelled_finalize_project_progress_leaves_cancelled_out() {
    let project = full_project();
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
    let refined = project.harness().join("work/specs/refined");
    fs::create_dir_all(&refined).expect("pasta das specs");
    fs::write(
        refined.join("SPEC-001-exemplo.md"),
        SPEC.replacen("type: feature\n", "type: feature\nparent: PRJ-001\n", 1),
    )
    .expect("gravar a spec");
    write_task(&project, "TASK-01", "done", "RF-01", "");
    write_task(&project, "TASK-02", "cancelled", "RF-02", "");
    write_task(&project, "TASK-03", "pending", "RF-03", "");
    let out = stdout_of(project.vostok().args(["project", "status", "PRJ-001"]));
    assert!(out.contains("Tarefas: 1 de 2 done"), "{out}");
}
