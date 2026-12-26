//! Testes de `vostok task detail brief` recortado (SPEC-123, TASK-03).

mod common;

use common::detail_fixture::*;
use common::Project;

const SPEC_BODY: &str = "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | O comando lê `src/lib.rs` e chama `parse_value`. |\n| RF-02 | O comando lê `src/sumiu.rs`. |\n| RF-03 | O comando lê `src/lib.rs` e `nome_que_nao_existe`. |\n\n## Casos de borda\n\n| ID | Caso | Resultado |\n|---|---|---|\n| CB-01 | Sem nada. | Segue. |\n\n## Contratos e interfaces\n\n```yaml\nValor: 1\n```\n\n## Componentes afetados\n\n| Caminho | Ação | Motivo |\n|---|---|---|\n| `src/outro.rs` | alterar | Leitura (RF-01 a RF-02) |\n| `src/novo.rs` | criar | Novo módulo (RF-02) |\n| `src/fora.rs` | alterar | Outro assunto (RF-03) |\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n| CT-01 | Caso. | Rodar. | Ok. | RF-01 |\n";

const DEPENDENCY_TECHNICAL: &str = "**Em uma frase**\n\nFrase da dependência.\n\n**O que muda**\n\n| Onde | O que muda |\n|---|---|\n| `src/lib.rs` | Muda tudo |\n";

fn brief_project() -> Project {
    let project = Project::new();
    let plan = profile_plan(
        "| TASK-01 | Tarefa TASK-01 | Faz. | tarefa | desenvolvedor | - | - | RF-01, CT-01 |\n| TASK-02 | Tarefa TASK-02 | Faz. | tarefa | desenvolvedor | - | TASK-01 | RF-02, RF-03, CB-01 |",
        "| TASK-01 | 0 | 2 | sim | não | não |\n| TASK-02 | 0 | 2 | sim | não | não |",
    );
    spec_and_plan(&project, "improvement", SPEC_BODY, &plan);
    score(&project);
    create_tasks(&project);
    let lib: String = (1..=100)
        .map(|n| {
            if n == 50 {
                "fn parse_value() {}\n".to_string()
            } else {
                format!("// linha {n}\n")
            }
        })
        .collect();
    write_file(&project, "src/lib.rs", &lib);
    project
}

fn brief(project: &Project, task: &str, extra: &[&str]) -> (bool, String, String) {
    let mut args = vec!["task", "detail", "brief", "SPEC-001", task];
    args.extend_from_slice(extra);
    run(project, &args)
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|found| found == line)
}

#[test]
fn brief_ids_cobertos_embute_as_linhas_da_spec() {
    let project = brief_project();
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(has_line(&stdout, "## IDs cobertos"), "{stdout}");
    assert!(
        has_line(&stdout, "| RF-02 | O comando lê `src/sumiu.rs`. |"),
        "{stdout}"
    );
    assert!(
        has_line(&stdout, "| CB-01 | Sem nada. | Segue. |"),
        "{stdout}"
    );
    assert!(!stdout.contains("| RF-01 |"), "{stdout}");
}

#[test]
fn brief_sem_id_diz_nenhum_id_coberto() {
    let project = brief_project();
    set_state(&project, "TASK-02", "covers", "[]");
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("Nenhum ID coberto"), "{stdout}");
    assert!(stdout.contains("## Contratos e interfaces"), "{stdout}");
}

#[test]
fn brief_embute_contratos_e_dependencia_done() {
    let project = brief_project();
    set_status(&project, "TASK-01", "done");
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01/tecnico.md",
        DEPENDENCY_TECHNICAL,
    );
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("## Contratos e interfaces"), "{stdout}");
    assert!(has_line(&stdout, "Valor: 1"), "{stdout}");
    assert!(has_line(&stdout, "### TASK-01"), "{stdout}");
    assert!(
        has_line(&stdout, "Em uma frase: Frase da dependência."),
        "{stdout}"
    );
    assert!(
        has_line(&stdout, "| `src/lib.rs` | Muda tudo |"),
        "{stdout}"
    );
}

#[test]
fn brief_dependencia_em_arquivo_unico_usa_detalhes_tecnicos() {
    let project = brief_project();
    let tasks = project.root().join("vostok/work/tasks/SPEC-001");
    std::fs::remove_dir_all(tasks.join("TASK-01")).unwrap();
    std::fs::remove_dir_all(tasks.join("TASK-02")).unwrap();
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-02.md",
        "---\nid: TASK-02\nspec: SPEC-001\ndepends_on: [TASK-01]\ncovers: [RF-02]\nstatus: pending\n---\n",
    );
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        &format!(
            "---\nid: TASK-01\nstatus: done\n---\n\n## Descrição\n\n### Detalhes técnicos\n\n{DEPENDENCY_TECHNICAL}\n## Execução\n"
        ),
    );
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(has_line(&stdout, "### TASK-01"), "{stdout}");
    assert!(
        has_line(&stdout, "Em uma frase: Frase da dependência."),
        "{stdout}"
    );
}

#[test]
fn brief_trechos_trazem_intervalo_e_nome() {
    let project = brief_project();
    set_config(&project, "detail_brief_window", "40");
    let (ok, stdout, stderr) = brief(&project, "TASK-01", &[]);
    assert!(ok, "{stderr}");
    assert!(has_line(&stdout, "## Trechos"), "{stdout}");
    assert!(
        has_line(&stdout, "- src/lib.rs:30-70 (parse_value)"),
        "{stdout}"
    );
    set_config(&project, "detail_brief_window", "10");
    let (_, narrow, _) = brief(&project, "TASK-01", &[]);
    assert!(
        has_line(&narrow, "- src/lib.rs:45-55 (parse_value)"),
        "{narrow}"
    );
}

#[test]
fn brief_caminho_ausente_diz_nao_encontrado() {
    let project = brief_project();
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(
        has_line(&stdout, "- src/sumiu.rs (não encontrado)"),
        "{stdout}"
    );
}

#[test]
fn brief_identificador_ausente_manda_ler_inteiro() {
    let project = brief_project();
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(
        has_line(
            &stdout,
            "- src/lib.rs (identificadores não encontrados: nome_que_nao_existe; leia o arquivo inteiro)"
        ),
        "{stdout}"
    );
}

#[test]
fn brief_componentes_ligados_entram_nos_trechos() {
    let project = brief_project();
    set_state(&project, "TASK-02", "covers", "[RF-02]");
    let (ok, stdout, stderr) = brief(&project, "TASK-02", &[]);
    assert!(ok, "{stderr}");
    assert!(
        has_line(&stdout, "- src/outro.rs (não encontrado)"),
        "{stdout}"
    );
    assert!(has_line(&stdout, "- src/novo.rs (a criar)"), "{stdout}");
    assert!(!stdout.contains("src/fora.rs"), "{stdout}");
}

fn long_project() -> Project {
    let project = Project::new();
    let rows: String = (1..=120)
        .map(|n| format!("| RF-{n:03} | {} |\n", "x".repeat(300)))
        .collect();
    let spec =
        format!("\n# Longa\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n{rows}");
    let covers: Vec<String> = (1..=120).map(|n| format!("RF-{n:03}")).collect();
    let plan = profile_plan(
        &format!(
            "| TASK-01 | Tarefa TASK-01 | Faz. | tarefa | desenvolvedor | - | - | {} |",
            covers.join(", ")
        ),
        "| TASK-01 | 0 | 2 | sim | não | não |",
    );
    spec_and_plan(&project, "improvement", &spec, &plan);
    score(&project);
    create_tasks(&project);
    project
}

#[test]
fn brief_longo_divide_em_partes() {
    let project = long_project();
    let (ok, first, stderr) = brief(&project, "TASK-01", &[]);
    assert!(ok, "{stderr}");
    assert!(
        first.chars().count() <= vostok::output_budget::OUTPUT_LIMIT,
        "{}",
        first.chars().count()
    );
    assert!(
        first.starts_with("# Briefing do detalhamento da TASK-01 da SPEC-001 (parte 1 de"),
        "{first}"
    );
    assert_eq!(
        first.lines().last(),
        Some("Continua: rode `vostok task detail brief SPEC-001 TASK-01 --parte 2` e leia a saída inteira.")
    );
    let (ok, second, stderr) = brief(&project, "TASK-01", &["--parte", "2"]);
    assert!(ok, "{stderr}");
    assert!(
        second.starts_with("# Briefing do detalhamento da TASK-01 da SPEC-001 (parte 2 de"),
        "{second}"
    );
    let saidas = project.harness().join(".state/saidas");
    let txt = std::fs::read_dir(saidas)
        .map(|dir| {
            dir.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(txt, 0);
}

#[test]
fn brief_imprime_o_limite_de_tarefas_por_subagente() {
    let project = brief_project();
    let line = "Tarefas por subagente de passada única: ";
    let (_, stdout, _) = brief(&project, "TASK-01", &[]);
    assert!(has_line(&stdout, &format!("{line}2")), "{stdout}");
    set_config(&project, "detail_tasks_per_subagent", "3");
    let (_, three, _) = brief(&project, "TASK-01", &[]);
    assert!(has_line(&three, &format!("{line}3")), "{three}");
    set_config(&project, "detail_tasks_per_subagent", "0");
    let (_, zero, _) = brief(&project, "TASK-01", &[]);
    assert!(has_line(&zero, &format!("{line}2")), "{zero}");
}

#[test]
fn brief_repetido_gera_a_mesma_saida() {
    let project = brief_project();
    let (_, first, _) = brief(&project, "TASK-02", &[]);
    let (_, second, _) = brief(&project, "TASK-02", &[]);
    assert!(first.contains("## IDs cobertos"), "{first}");
    assert_eq!(first, second);
}
