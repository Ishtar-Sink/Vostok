//! A subseção "Subtarefas" nas validações da tarefa (SPEC-116, CT-01 a CT-03 e CB-13).

mod common;
mod quick_fixture;

use common::cancel_fixture::{write_single_task, write_spec, TaskSpec};
use common::detail_fixture::{
    fill_task, planned_six_tasks, run, set_status, task_file, two_roots_project, validators,
    write_file,
};
use common::Project;
use quick_fixture::assert_has;

const VALID: &str = "- SUB-01: Recusa o vazio\n  - Teste: `cargo test vazio`\n  - Arquivos do teste: `tests/a.rs`, `tests/b.rs`\n  - Falha esperada: `cannot find`\n  - Passos: 1\n- SUB-02: Aceita o cheio\n  - Teste: `cargo test cheio`\n  - Arquivos do teste: `tests/a.rs`\n  - Passos: 2\n- SUB-03: Texto\n  - Prova: `grep -q x a.txt`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";
/// Primeiras linhas do roteiro: o título "Subtarefas" fica na linha 15 e a lista começa na 17.
const HEAD: &str = "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Um.\n2. Dois.\n3. Três.\n\n";
/// Segundo item válido, com os passos que faltam ao primeiro.
const REST: &str = "- SUB-02: Dois\n  - Prova: `true dois`\n  - Motivo: texto\n  - Passos: 2, 3\n";

/// A lista com uma descrição logo depois do título de cada item.
fn described(list: &str) -> String {
    let line = |line: &str| match line.starts_with("- SUB") {
        true => format!("{line}\n  - Descrição: Faz.\n"),
        false => format!("{line}\n"),
    };
    list.lines().map(line).collect()
}

fn execution_path(id: &str) -> String {
    format!("vostok/work/tasks/SPEC-001/{id}/execucao.md")
}

fn write_list(project: &Project, id: &str, list: &str) {
    let text = format!("{HEAD}### Subtarefas\n\n{list}");
    write_file(project, &execution_path(id), &text);
}

fn project_with_task() -> Project {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    project
}

#[track_caller]
fn refused(project: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = run(project, args);
    println!("\n$ vostok {}\n{stdout}{stderr}", args.join(" "));
    assert!(!ok, "{args:?} passou\n{stdout}");
    stderr
}

#[track_caller]
fn passes(project: &Project, args: &[&str]) {
    let (ok, stdout, stderr) = run(project, args);
    println!("\n$ vostok {}\n{stdout}{stderr}", args.join(" "));
    assert!(ok, "{args:?}\n{stderr}");
}

fn state_value(project: &Project, id: &str, key: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    let prefix = format!("{key}: ");
    let found = state.lines().find_map(|line| line.strip_prefix(&prefix));
    found.unwrap_or_default().to_string()
}

/// TASK-03 com a dependência pronta e o roteiro `execution`, detalhada e registrada.
fn recorded(execution: &str) -> Project {
    let project = planned_six_tasks();
    set_status(&project, "TASK-01", "done");
    fill_task(&project, "TASK-03", "RF-03");
    write_file(&project, &execution_path("TASK-03"), execution);
    for action in ["validate", "record"] {
        passes(&project, &["task", "detail", action, "SPEC-001", "TASK-03"]);
    }
    project
}

#[test]
fn ct01_valid_list_survives_the_record_and_changes_the_hash() {
    let head = HEAD.replace(
        "1. Um.\n",
        "1. Um.\n\n```text\n### Subtarefas\n- SUB-09: exemplo\n```\n\n",
    );
    let execution = format!("{head}### Subtarefas\n\n{}", described(VALID));
    let with_list = recorded(&execution);
    assert_eq!(task_file(&with_list, "TASK-03", "execucao.md"), execution);
    let hash = state_value(&with_list, "TASK-03", "content_hash");
    let without_list = recorded(&format!("{}\n", head.trim_end()));
    assert_eq!(hash.len(), 64, "{hash}");
    assert_ne!(hash, state_value(&without_list, "TASK-03", "content_hash"));
}

/// Lista com um defeito e a mensagem inteira que ele produz.
fn invalid_lists() -> Vec<(String, &'static str)> {
    // Primeiro item com as linhas de campo dadas; o segundo é sempre `REST`.
    let first = |fields: &str| format!("- SUB-01: Um\n{fields}{REST}");
    let proof = "  - Prova: `true um`\n  - Motivo: texto\n";
    let test = "  - Teste: `true um`\n  - Arquivos do teste: `a.rs`\n";
    let steps = "  - Passos: 1\n";
    vec![
        ("- SUB-01: Um\n  - Prova: `true`\n  - Motivo: texto\n  - Passos: 1, 2, 3\n".into(), "execucao.md, linha 15: a subseção 'Subtarefas' tem menos de duas subtarefas; divida em duas ou mais ou remova a subseção"),
        (String::new(), "execucao.md, linha 15: a subseção 'Subtarefas' tem menos de duas subtarefas; divida em duas ou mais ou remova a subseção"),
        (format!("{VALID}\n### Subtarefas\n\n{VALID}"), "execucao.md, linha 31: a subseção 'Subtarefas' está repetida; deixe uma só, depois de 'Passos'"),
        (VALID.replace("SUB-02", "SUB-2"), "execucao.md, linha 22: SUB-2: o ID esperado aqui é SUB-02; numere a partir de SUB-01, sem pular"),
        (VALID.replace(": Aceita o cheio", ":"), "execucao.md, linha 22: SUB-02: título vazio; escreva '- SUB-NN: título'"),
        (format!("solta\n{VALID}"), "execucao.md, linha 17: linha fora do formato; escreva '- SUB-NN: título' ou um campo recuado '- Campo: valor'"),
        (first(&format!("{proof}{steps}  solta\n")), "execucao.md, linha 21: SUB-01: linha fora do formato; escreva '- SUB-NN: título' ou um campo recuado '- Campo: valor'"),
        (first(&format!("{proof}{steps}  - Nota: x\n")), "execucao.md, linha 21: SUB-01: campo 'Nota' desconhecido; use Descrição, Teste, Prova, Arquivos do teste, Falha esperada, Motivo ou Passos"),
        (first(&format!("{proof}{steps}{steps}")), "execucao.md, linha 21: SUB-01: campo 'Passos' repetido; deixe um só"),
        (first(&format!("{test}  - Prova: `true`\n{steps}")), "execucao.md, linha 17: SUB-01: tem 'Teste' e 'Prova'; deixe só um"),
        (first(steps), "execucao.md, linha 17: SUB-01: sem 'Teste' nem 'Prova'; acrescente um dos dois"),
        (first(&format!("  - Teste: `true um`\n{steps}")), "execucao.md, linha 17: SUB-01: sem 'Arquivos do teste'; acrescente o campo com os caminhos entre crases"),
        (first(&format!("  - Prova: `true um`\n{steps}")), "execucao.md, linha 17: SUB-01: sem 'Motivo'; diga por que não há teste possível"),
        (first(&format!("  - Prova: `true um`\n  - Motivo:\n{steps}")), "execucao.md, linha 19: SUB-01: sem 'Motivo'; diga por que não há teste possível"),
        (first(&format!("{test}  - Motivo: x\n{steps}")), "execucao.md, linha 20: SUB-01: 'Motivo' não vale com 'Teste'; tire o campo"),
        (first(&format!("{proof}  - Arquivos do teste: `a.rs`\n{steps}")), "execucao.md, linha 20: SUB-01: 'Arquivos do teste' não vale com 'Prova'; tire o campo"),
        (first(&format!("{proof}  - Falha esperada: `x`\n{steps}")), "execucao.md, linha 20: SUB-01: 'Falha esperada' não vale com 'Prova'; tire o campo"),
        (first(&format!("  - Teste: true um\n  - Arquivos do teste: `a.rs`\n{steps}")), "execucao.md, linha 18: SUB-01: 'Teste' precisa de valor entre crases, numa linha só"),
        (first(&format!("  - Teste: `true um`\n  - Arquivos do teste: `a.rs`, b.rs\n{steps}")), "execucao.md, linha 19: SUB-01: 'Arquivos do teste' precisa de valor entre crases, numa linha só"),
        (first(&format!("{test}  - Falha esperada: ``\n{steps}")), "execucao.md, linha 20: SUB-01: 'Falha esperada' precisa de valor entre crases, numa linha só"),
        (first(&format!("  - Prova: `echo `date``\n  - Motivo: texto\n{steps}")), "execucao.md, linha 18: SUB-01: o comando de 'Prova' tem crase no meio; use $(...) no lugar das crases"),
        (first(&format!("  - Teste: `true um`\n  - Arquivos do teste: `/tmp/a.rs`\n{steps}")), "execucao.md, linha 19: SUB-01: o arquivo '/tmp/a.rs' sai do projeto; use o caminho a partir da raiz do projeto"),
        (first(&format!("  - Teste: `true um`\n  - Arquivos do teste: `a/../../b.rs`\n{steps}")), "execucao.md, linha 19: SUB-01: o arquivo 'a/../../b.rs' sai do projeto; use o caminho a partir da raiz do projeto"),
        (first(&format!("  - Teste: `true dois`\n  - Arquivos do teste: `a.rs`\n{steps}")), "execucao.md, linha 22: SUB-02: o comando é igual ao da SUB-01; use um comando mais específico em cada uma"),
        (first(proof), "execucao.md, linha 17: SUB-01: 'Passos' sem números separados por vírgula; escreva '- Passos: 1, 2'"),
        (first(&format!("{proof}  - Passos: 1 e 2\n")), "execucao.md, linha 20: SUB-01: 'Passos' sem números separados por vírgula; escreva '- Passos: 1, 2'"),
        (first(&format!("{proof}  - Passos: 1, 7\n")), "execucao.md, linha 20: SUB-01: o passo 7 não existe em 'Passos'; use um número da lista"),
        (first(&format!("{proof}  - Passos: 1, 1\n")), "execucao.md, linha 20: SUB-01: o passo 1 está repetido; cite-o uma vez"),
        (first(&format!("{proof}  - Passos: 1, 2\n")), "execucao.md, linha 24: SUB-02: o passo 2 já está na SUB-01; deixe-o em uma só"),
        (VALID.replace("  - Passos: 3\n", "  - Passos: 2\n"), "execucao.md, linha 15: o passo 3 não está em nenhuma subtarefa; acrescente-o aos 'Passos' de uma delas"),
    ]
}

#[test]
fn ct02_each_invalid_list_is_refused_with_the_fix() {
    let project = project_with_task();
    let validate = ["task", "detail", "validate", "SPEC-001", "TASK-01"];
    write_list(&project, "TASK-01", &described(VALID));
    passes(&project, &validate);
    for (list, message) in invalid_lists() {
        write_list(&project, "TASK-01", &list);
        assert_has(&refused(&project, &validate), message);
    }
    let early = HEAD.replace(
        "### Passos",
        &format!("### Subtarefas\n\n{VALID}\n### Passos"),
    );
    write_file(&project, &execution_path("TASK-01"), &early);
    assert_has(
        &refused(&project, &validate),
        "execucao.md, linha 9: a subseção 'Subtarefas' vem antes de 'Passos'; mova-a para depois",
    );
    write_list(&project, "TASK-01", &described(VALID));
    let criteria = task_file(&project, "TASK-01", "criterios.md");
    let line = criteria.lines().count() + 2;
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01/criterios.md",
        &format!("{}\n\n### Subtarefas\n", criteria.trim_end_matches('\n')),
    );
    assert_has(
        &refused(&project, &validate),
        &format!("criterios.md, linha {line}: a subseção 'Subtarefas' está fora do lugar; deixe uma só, no execucao.md, depois de 'Passos'"),
    );
}

#[test]
fn ct01_description_is_required_and_checked() {
    const GIVEN: &str = "  - Descrição: Faz.\n";
    const TEST_LINE: &str = "  - Teste: `cargo test vazio`\n";
    let project = project_with_task();
    let validate = ["task", "detail", "validate", "SPEC-001", "TASK-01"];
    let valid = described(VALID);
    let first = |field: &str| valid.replacen(GIVEN, field, 1);
    let sized = |size: usize| first(&format!("  - Descrição: {}\n", "é".repeat(size)));
    let moved = first("").replacen(TEST_LINE, &format!("{TEST_LINE}{GIVEN}"), 1);
    let cases = [
        (first(""), "linha 17: SUB-01: sem 'Descrição'"),
        (
            first("  - Descrição:\n"),
            "linha 18: SUB-01: 'Descrição' vazia",
        ),
        (
            first(&format!("{GIVEN}    e mais.\n")),
            "linha 19: SUB-01: 'Descrição' precisa caber numa linha só",
        ),
        (
            sized(301),
            "linha 18: SUB-01: 'Descrição' tem 301 caracteres (máximo: 300)",
        ),
        (
            moved,
            "linha 19: SUB-01: 'Descrição' vem logo depois do título",
        ),
    ];
    for (list, message) in cases {
        write_list(&project, "TASK-01", &list);
        let stderr = refused(&project, &validate);
        assert_has(&stderr, message);
        assert!(!stderr.contains("SUB-02:"), "{stderr}");
    }
    write_list(&project, "TASK-01", &sized(300));
    passes(&project, &validate);
}

#[test]
fn ct01_missing_description_stops_validation_record_and_adjust() {
    let message = "SUB-01: sem 'Descrição'";
    let project = project_with_task();
    write_list(&project, "TASK-01", VALID);
    for (ok, stderr) in validators(&project) {
        assert!(!ok, "{stderr}");
        assert_has(&stderr, message);
    }
    let detail = |action| ["task", "detail", action, "SPEC-001", "TASK-01"];
    assert_has(&refused(&project, &detail("validate")), message);

    let planned = planned_six_tasks();
    set_status(&planned, "TASK-01", "done");
    fill_task(&planned, "TASK-03", "RF-03");
    write_list(&planned, "TASK-03", VALID);
    let files = || ["registro.md", "estado.yml"].map(|name| task_file(&planned, "TASK-03", name));
    let before = files();
    let record = ["task", "detail", "record", "SPEC-001", "TASK-03"];
    assert_has(&refused(&planned, &record), message);
    assert_eq!(files(), before);
}

#[test]
fn ct02_old_list_reads_and_the_adjustment_asks_for_it() {
    let project = project_with_task();
    write_list(&project, "TASK-01", VALID);
    set_status(&project, "TASK-01", "done");
    let show = ["task", "subtask", "show", "SPEC-001", "TASK-01"];
    let (ok, stdout, stderr) = run(&project, &show);
    assert!(ok, "{stderr}");
    assert_has(&stdout, "SUB-03");

    write_list(&project, "TASK-02", VALID);
    set_status(&project, "TASK-02", "in_progress");
    let adjust = ["task", "adjust", "validate", "SPEC-001", "TASK-02"];
    assert_has(
        &refused(&project, &adjust),
        "linha 17: SUB-01: sem 'Descrição'",
    );
}

#[test]
fn ct02_every_problem_comes_out_at_once() {
    let project = project_with_task();
    let list = VALID
        .replace("SUB-03", "SUB-04")
        .replace("  - Motivo: texto, sem teste possível\n", "")
        .replace("  - Passos: 1\n", "  - Passos: 2\n");
    write_list(&project, "TASK-01", &list);
    let stderr = refused(
        &project,
        &["task", "detail", "validate", "SPEC-001", "TASK-01"],
    );
    for message in [
        "linha 15: o passo 1 não está em nenhuma subtarefa;",
        "SUB-04: o ID esperado aqui é SUB-03;",
        "SUB-04: sem 'Motivo';",
    ] {
        assert_has(&stderr, message);
    }
}

#[test]
fn ct02_every_validation_refuses_the_list() {
    let message = "SUB-03: tem 'Teste' e 'Prova'; deixe só um";
    let list = VALID.replace("  - Motivo:", "  - Teste: `true`\n  - Motivo:");
    let project = project_with_task();
    write_list(&project, "TASK-01", &list);
    for (ok, stderr) in validators(&project) {
        assert!(!ok, "{stderr}");
        assert_has(&stderr, message);
    }
    let detail = |action| ["task", "detail", action, "SPEC-001", "TASK-01"];
    assert_has(&refused(&project, &detail("validate")), message);

    let planned = planned_six_tasks();
    set_status(&planned, "TASK-01", "done");
    fill_task(&planned, "TASK-03", "RF-03");
    write_list(&planned, "TASK-03", &list);
    let files = || ["registro.md", "estado.yml"].map(|name| task_file(&planned, "TASK-03", name));
    let before = files();
    let record = ["task", "detail", "record", "SPEC-001", "TASK-03"];
    assert_has(&refused(&planned, &record), message);
    assert_eq!(files(), before);
}

#[test]
fn ct03_single_file_task_is_refused_with_migrate() {
    let project = Project::new();
    write_spec(&project, "planned");
    write_single_task(
        &project,
        &TaskSpec {
            id: "TASK-01",
            status: "pending",
            depends_on: &[],
            closes_after: &[],
            covers: &["RF-01"],
        },
    );
    let validate = ["task", "detail", "validate", "SPEC-001", "TASK-01"];
    let without_list = refused(&project, &validate);
    assert!(
        !without_list.contains("vostok task migrate"),
        "{without_list}"
    );
    let path = "vostok/work/tasks/SPEC-001/TASK-01.md";
    let text = std::fs::read_to_string(project.root().join(path)).unwrap();
    let list = VALID.replace("  - Passos: 3\n", "");
    let changed = text.replace(
        "## Registro de execução",
        &format!("### Subtarefas\n\n{list}\n## Registro de execução"),
    );
    write_file(&project, path, &changed);
    let stderr = refused(&project, &validate);
    assert_has(&stderr, "a subseção 'Subtarefas' só vale na tarefa em pasta; converta com: vostok task migrate SPEC-001");
    assert!(!stderr.contains("SUB-"), "{stderr}");
}
