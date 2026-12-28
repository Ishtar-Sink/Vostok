//! Plano do lote de conferência do `task reviews` (SPEC-111).

mod common;

use common::closing::checked_ahead;
use common::detail_fixture::set_status;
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

fn lot_files(project: &Project, id: &str, closes_after: &str) {
    let folder = format!("vostok/work/tasks/SPEC-001/{id}");
    let files = [
        ("estado.yml", format!("id: {id}\nspec: SPEC-001\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: []\ncloses_after: [{closes_after}]\ncovers: [RF-01]\ntype: tarefa\nlabels: [SPEC-001, simples]\nstatus: pending\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n")),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n".to_string()),
        ("verificacao.md", "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n".to_string()),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n".to_string()),
        ("executivo.md", "Resumo.\n".to_string()),
        ("tecnico.md", "Detalhes.\n".to_string()),
        ("registro.md", "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n".to_string()),
    ];
    for (name, content) in files {
        write(project, &format!("{folder}/{name}"), &content);
    }
}

fn lot_project(tasks: &[(&str, &str)], execute: bool) -> Project {
    let project = Project::new();
    with_review_kinds(&project, "");
    write(&project, "valor.txt", "a\n");
    for (id, closes_after) in tasks {
        lot_files(&project, id, closes_after);
    }
    if !execute {
        return project;
    }
    for (id, _) in tasks {
        for args in [
            vec!["adjust", "record-manual"],
            vec!["approve", "approve"],
            vec!["start"],
        ] {
            project
                .vostok()
                .arg("task")
                .args(&args)
                .args(["SPEC-001", id])
                .assert()
                .success();
        }
        checked_ahead(&project, "SPEC-001", id).assert().success();
    }
    project
}

fn review_on(project: &Project, id: &str, args: &[&str]) {
    project
        .vostok()
        .args(["task", "evidence", "SPEC-001", id])
        .args(args)
        .assert()
        .success();
}

fn reviews(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .args(["task", "reviews", "SPEC-001"])
        .args(args)
        .assert()
        .success();
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

/// Separa a saída nas linhas `Versão: <hash> (TASK-NN)` do fim; devolve o que vem antes e as tarefas.
fn split_versions(text: &str) -> (String, Vec<String>) {
    let (before, after) = text.split_at(text.find("Versão: ").expect(text));
    let tasks = after
        .lines()
        .map(|line| {
            let version = line.strip_prefix("Versão: ").expect(text);
            let (hash, task) = version.split_once(" (").expect(text);
            assert_eq!(hash.len(), 12, "{text}");
            assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{text}");
            task.strip_suffix(')').expect(text).to_string()
        })
        .collect();
    (before.to_string(), tasks)
}

fn accept(project: &Project, ids: &[&str]) {
    for id in ids {
        review_on(project, id, &["--reviewed", "EV-01"]);
    }
}

fn mixed_lot() -> Project {
    let project = lot_project(
        &[
            ("TASK-01", "TASK-07"),
            ("TASK-02", ""),
            ("TASK-03", ""),
            ("TASK-04", "TASK-05"),
            ("TASK-05", ""),
            ("TASK-06", "TASK-03"),
            ("TASK-07", ""),
        ],
        true,
    );
    accept(&project, &["TASK-01", "TASK-04", "TASK-05", "TASK-06"]);
    review_on(
        &project,
        "TASK-02",
        &["--rejected", "EV-01", "--motivo", "cor errada"],
    );
    set_status(&project, "TASK-07", "done");
    project
}

const ALL_TASKS: [&str; 7] = [
    "TASK-01", "TASK-02", "TASK-03", "TASK-04", "TASK-05", "TASK-06", "TASK-07",
];

#[test]
fn batch_plan_orders_accepted_then_rejected_and_leaves_the_rest_unnumbered() {
    let text = reviews(&mixed_lot(), &ALL_TASKS);
    let block = "### Plano do lote da SPEC-001\n\n| Ordem | Tarefa | Ação | Motivo |\n|---|---|---|---|\n| 1 | TASK-01 | finalizar | evidências aceitas |\n| 2 | TASK-05 | finalizar | evidências aceitas |\n| 3 | TASK-04 | finalizar | evidências aceitas; depois de TASK-05 |\n| 4 | TASK-02 | corrigir | recusada: EV-01 |\n| - | TASK-03 | perguntar | a conferir: EV-01 |\n| - | TASK-06 | aguardar | espera TASK-03 (awaiting_review) |\n| - | TASK-07 | fora do lote | status done |\n\nDepois da resposta do usuário, rode vostok task reviews de novo para refazer o plano.\n";
    let (before, versions) = split_versions(&text);
    assert!(before.ends_with(block), "{text}");
    assert_eq!(versions, ALL_TASKS[..6], "{text}");
}

#[test]
fn batch_plan_comes_after_the_existing_tables() {
    let text = reviews(&mixed_lot(), &[]);
    assert!(
        text.contains("| Tarefa | Status | A conferir | Não geradas | Aceitas | Recusadas |"),
        "{text}"
    );
    let plan = text.find("### Plano do lote da SPEC-001").expect(&text);
    let tables = text.find("### Conferências da SPEC-001").expect(&text);
    assert!(plan > tables, "{text}");
}

#[test]
fn batch_plan_lists_only_the_cited_tasks() {
    let text = reviews(&mixed_lot(), &["TASK-03"]);
    assert!(
        text.contains("| - | TASK-03 | perguntar | a conferir: EV-01 |"),
        "{text}"
    );
    assert!(!text.contains("| TASK-01 | finalizar"), "{text}");
}

#[test]
fn batch_plan_marks_a_closes_after_cycle_as_waiting() {
    let project = lot_project(&[("TASK-01", "TASK-02"), ("TASK-02", "TASK-01")], true);
    accept(&project, &["TASK-01", "TASK-02"]);
    let text = reviews(&project, &[]);
    for id in ["TASK-01", "TASK-02"] {
        let line = format!("| - | {id} | aguardar | closes_after em ciclo: TASK-01, TASK-02 |");
        assert!(text.contains(&line), "{text}");
    }
    assert!(!text.contains("| finalizar |"), "{text}");
}

#[test]
fn batch_plan_without_pending_decision_has_no_question_footer() {
    let project = lot_project(&[("TASK-01", "")], true);
    accept(&project, &["TASK-01"]);
    let text = reviews(&project, &[]);
    assert!(!text.contains("Depois da resposta do usuário"), "{text}");
    let (before, versions) = split_versions(&text);
    assert!(
        before.ends_with("| 1 | TASK-01 | finalizar | evidências aceitas |\n"),
        "{text}"
    );
    assert_eq!(versions, ["TASK-01"], "{text}");
}

#[test]
fn batch_plan_of_an_empty_lot_says_so() {
    let project = lot_project(&[("TASK-01", "")], false);
    let text = reviews(&project, &[]);
    assert!(text.contains("### Plano do lote da SPEC-001"), "{text}");
    assert!(text.contains("Nenhuma tarefa no lote."), "{text}");
}
