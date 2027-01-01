//! `vostok task subtask` na tarefa de spec: a falha antes do código, o acerto depois e as recusas
//! (SPEC-116, RF-03 a RF-08, CT-04 a CT-14).

mod common;
mod quick_fixture;

use common::advancing::{criteria, ok, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, assert_line, delivery_args, exits, DELIVERY};
use serde_json::{json, Value};

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const STATE: &str = "id: TASK-01\nspec: SPEC-001\nstatus: in_progress\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n";
const STEPS: &str =
    "### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Um.\n2. Dois.\n3. Três.\n";
const FIRST: &str = "- SUB-01: Recusa o vazio\n  - Descrição: Recusa.\n  - Teste: `. ./prova.sh tests/um.rs`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: 1\n";
const SECOND: &str = "- SUB-02: Aceita o cheio\n  - Descrição: Aceita.\n  - Teste: `. ./prova.sh tests/dois.rs`\n  - Arquivos do teste: `tests/dois.rs`\n  - Passos: 2\n";
const THIRD: &str = "- SUB-03: Texto da ajuda\n  - Descrição: Explica.\n  - Prova: `. ./prova.sh`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";
const SECOND_CARD: &str = "### SUB-02: Aceita o cheio\n\nStatus: em execução\nDescrição: Aceita.\n\nPassos:\n2. Dois.\n\nTeste: . ./prova.sh tests/dois.rs\nArquivos do teste: tests/dois.rs\nAntes: -\nDepois: -\nEntrega: -";
const FAILS: &str = "echo 'tests/um.rs:3: falhou'; exit 101";
const FAILS_SECOND: &str = "echo 'tests/dois.rs:3: falhou'; exit 101";
const PASSES: &str = "echo passou";
const RED: &str = "vostok task subtask red SPEC-001 TASK-01";
const GREEN: &str = "vostok task subtask green SPEC-001 TASK-01 --delivery \"<frase>\"";

/// Tarefa em execução, com o baseline coletado e a lista dada.
fn running_task(list: &str) -> Project {
    let project = Project::new();
    write_file(&project, "a.txt", "um\n");
    write_file(&project, "tests/um.rs", "teste um\n");
    write_file(&project, "tests/dois.rs", "teste dois\n");
    let spec = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
    write_file(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        spec,
    );
    for (name, text) in [
        ("estado.yml", STATE.to_string()),
        ("execucao.md", format!("{STEPS}{list}")),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ] {
        write_file(&project, &format!("{TASK_DIR}/{name}"), &text);
    }
    ok(&project, &["task", "baseline", "SPEC-001", "TASK-01"]);
    project
}

fn three() -> Project {
    running_task(&format!("\n### Subtarefas\n\n{FIRST}{SECOND}{THIRD}"))
}

fn read(project: &Project, name: &str) -> String {
    std::fs::read_to_string(project.root().join(TASK_DIR).join(name)).unwrap()
}

fn state(project: &Project) -> String {
    read(project, "estado.yml")
}

/// Texto de uma saída gravada da prova; `None` quando nenhuma subtarefa a tem.
fn saved(project: &Project, name: &str) -> Option<String> {
    let folder = project
        .root()
        .join(TASK_DIR)
        .join("evidencias/validation/subtasks");
    let entries = std::fs::read_dir(folder).ok()?;
    entries
        .filter_map(|entry| std::fs::read_to_string(entry.unwrap().path().join(name)).ok())
        .next()
}

/// Roda o comando com a prova trocada por `script`.
#[track_caller]
fn prove(project: &Project, verb: &str, script: &str, code: i32) -> String {
    write_file(project, "prova.sh", &format!("{script}\n"));
    let ids = ["task", "subtask", verb, "SPEC-001", "TASK-01"];
    let args = [&ids[..], delivery_args(verb)].concat();
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

#[track_caller]
fn show(project: &Project, extra: &[&str], code: i32) -> String {
    let mut args = vec!["task", "subtask", "show", "SPEC-001", "TASK-01"];
    args.extend_from_slice(extra);
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

#[track_caller]
fn shown_json(project: &Project, extra: &[&str]) -> Value {
    let args = [extra, &["--json"]].concat();
    let mut value: Value = serde_json::from_str(&show(project, &args, 0)).unwrap();
    for item in value["subtarefas"].as_array_mut().unwrap() {
        let fields = item.as_object_mut().unwrap();
        fields.remove("iniciada_em");
        fields.remove("concluida_em");
    }
    value
}

/// Recusa que não muda nada no `estado.yml`.
#[track_caller]
fn refused(project: &Project, verb: &str, script: &str, code: i32) -> String {
    let before = state(project);
    let output = prove(project, verb, script, code);
    assert_eq!(state(project), before);
    output
}

#[test]
fn ct04_show_lists_the_three_states() {
    let project = three();
    prove(&project, "red", FAILS, 0);
    prove(&project, "green", PASSES, 0);
    prove(&project, "red", FAILS_SECOND, 0);
    let text = show(&project, &[], 0);
    for line in [
        "### Subtarefas: SPEC-001/TASK-01",
        "| ID | Título | Estado | Antes | Depois | Observação |",
        "| SUB-01 | Recusa o vazio | concluída | falhou (101) | passou (0) | - |",
        "| SUB-02 | Aceita o cheio | em execução | falhou (101) | - | - |",
        "| SUB-03 | Texto da ajuda | pendente | - | - | - |",
        "Subtarefas: 1 de 3 prontas",
        &format!("Próximo: escrever o código mínimo e rodar {GREEN}"),
    ] {
        assert_line(&text, line);
    }
    let first = json!({"id": "SUB-01", "titulo": "Recusa o vazio", "descricao": "Recusa.", "tipo": "teste", "estado": "done", "etapa": null, "antes": 101, "depois": 0, "teste_mudou": false, "passos": ["Um."], "comando": ". ./prova.sh tests/um.rs", "motivo": null, "entrega": DELIVERY});
    let second = json!({"id": "SUB-02", "titulo": "Aceita o cheio", "descricao": "Aceita.", "tipo": "teste", "estado": "in_progress", "etapa": "codigo", "antes": 101, "depois": null, "teste_mudou": false, "passos": ["Dois."], "comando": ". ./prova.sh tests/dois.rs", "motivo": null, "entrega": null});
    let third = json!({"id": "SUB-03", "titulo": "Texto da ajuda", "descricao": "Explica.", "tipo": "prova", "estado": "pending", "etapa": null, "antes": null, "depois": null, "teste_mudou": false, "passos": ["Três."], "comando": ". ./prova.sh", "motivo": "texto, sem teste possível", "entrega": null});
    let expected = |items: Vec<&Value>| {
        json!({
            "tarefa": "SPEC-001/TASK-01", "prontas": 1, "total": 3, "atual": "SUB-02",
            "subtarefas": items, "parar": null,
            "proximo": format!("escrever o código mínimo e rodar {GREEN}"), "codigo": 0,
        })
    };
    let all = expected(vec![&first, &second, &third]);
    assert_eq!(shown_json(&project, &[]), all);
    assert_eq!(shown_json(&project, &["SUB-02"]), expected(vec![&second]));
    let one = show(&project, &["SUB-02"], 0);
    assert_has(&one, "### SUB-02: Aceita o cheio");
    assert!(!one.contains("SUB-01:"), "{one}");
    assert_has(&show(&project, &["SUB-09"], 1), "SUB-09 não existe");
}

#[test]
fn ct05_red_records_a_failure_that_cites_the_test() {
    let project = three();
    let text = prove(&project, "red", FAILS, 0);
    assert_eq!(
        text,
        format!("SPEC-001/TASK-01, SUB-01: falha confirmada (código de saída 101)\nSubtarefas: 0 de 3 prontas\nPróximo: escrever o código mínimo e rodar {GREEN}\n")
    );
    let state = state(&project);
    for part in [
        "status: red",
        "before_exit: 101",
        "before_at: 20",
        "after_exit: null",
    ] {
        assert_has(&state, part);
    }
    let output = saved(&project, "before.out");
    assert_eq!(output.as_deref(), Some("tests/um.rs:3: falhou\n"));
}

#[test]
fn ct06_compile_error_counts_only_when_it_cites_the_test() {
    let project = three();
    let elsewhere =
        "echo 'error[E0425]: cannot find function'; echo '  --> src/outro.rs:3:5' >&2; exit 101";
    let text = refused(&project, "red", elsewhere, 3);
    assert_line(
        &text,
        "SPEC-001/TASK-01, SUB-01: a falha não cita o arquivo do teste (código de saída 101)",
    );
    assert_line(&text, "Arquivos citados: src/outro.rs");
    assert_line(&text, "Parar: a falha antes do código não foi confirmada");
    assert_has(&text, "declarar 'Falha esperada:' com um ajuste e rodar");
    let own =
        "echo 'error[E0425]: cannot find function'; echo '  --> tests/um.rs:3:5' >&2; exit 101";
    prove(&project, "red", own, 0);
    assert_has(&state(&project), "status: red");
}

#[test]
fn ct07_invalid_failures_keep_the_state() {
    for (script, summary, stop) in [
        (
            "echo tests/um.rs; comando-que-nao-existe",
            "o comando não existe ou não tem permissão (código de saída 127)",
            "Parar: a prova não chegou a rodar",
        ),
        (
            "echo tests/um.rs; kill -KILL $$",
            "a prova foi interrompida (código de saída 137)",
            "Parar: a prova não terminou",
        ),
        (
            "echo '$ . ./prova.sh tests/um.rs'; exit 1",
            "a falha não cita o arquivo do teste (código de saída 1)",
            "Parar: a falha antes do código não foi confirmada",
        ),
    ] {
        let project = three();
        let text = refused(&project, "red", script, 3);
        assert_line(&text, &format!("SPEC-001/TASK-01, SUB-01: {summary}"));
        assert_line(&text, stop);
        assert!(text.trim_end().ends_with(RED), "{text}");
    }
    for (command, code) in [("./sem-permissao", 126), ("./nao-existe", 127)] {
        let direct = FIRST.replace(". ./prova.sh", &format!("echo tests/um.rs; {command}"));
        let project = running_task(&format!("\n### Subtarefas\n\n{direct}{SECOND}{THIRD}"));
        write_file(&project, "sem-permissao", "echo oi\n");
        let text = refused(&project, "red", FAILS, 3);
        assert_has(
            &text,
            &format!("o comando não existe ou não tem permissão (código de saída {code})"),
        );
        assert_line(&text, "Parar: a prova não chegou a rodar");
    }
    let project = three();
    std::fs::remove_file(project.root().join("tests/um.rs")).unwrap();
    let text = refused(&project, "red", FAILS, 1);
    assert_has(
        &text,
        "o arquivo do teste não existe: tests/um.rs; crie o teste ou ajuste 'Arquivos do teste'",
    );
}

#[test]
fn ct08_expected_failure_replaces_the_citation() {
    let expected = FIRST.replace(
        "  - Passos",
        "  - Falha esperada: `cannot find`\n  - Passos",
    );
    let project = running_task(&format!("\n### Subtarefas\n\n{expected}{SECOND}{THIRD}"));
    let text = refused(&project, "red", FAILS, 3);
    assert_line(&text, "SPEC-001/TASK-01, SUB-01: a saída não traz a falha esperada `cannot find` (código de saída 101)");
    prove(&project, "red", "echo 'cannot find function'; exit 101", 0);
    assert_has(&state(&project), "status: red");
}

#[test]
fn ct09_passing_test_is_refused_before_the_code() {
    let project = three();
    for script in [PASSES, "echo 'running 0 tests'"] {
        let text = refused(&project, "red", script, 3);
        assert_line(
            &text,
            "SPEC-001/TASK-01, SUB-01: o teste já passa antes do código",
        );
        assert_line(&text, "Causas prováveis: o filtro não encontra o teste; o teste não exercita o comportamento novo; o código já foi escrito");
        assert_line(&text, "Parar: a falha antes do código não foi confirmada");
        assert_line(
            &text,
            &format!("Próximo: corrigir o teste ou desfazer o código e rodar {RED}"),
        );
    }
}

#[test]
fn ct10_full_cycle_records_the_step_and_shows_the_next() {
    let project = three();
    prove(&project, "red", FAILS, 0);
    let text = prove(&project, "green", PASSES, 0);
    assert_eq!(
        text,
        format!("SPEC-001/TASK-01, SUB-01: feita (código de saída 0)\nSubtarefas: 1 de 3 prontas\n\n{SECOND_CARD}\n\nPróximo: escrever o teste da SUB-02 e rodar {RED}\n")
    );
    let state = state(&project);
    for part in ["status: done", "after_exit: 0", "after_at: 20"] {
        assert_has(&state, part);
    }
    assert_eq!(saved(&project, "after.out").as_deref(), Some("passou\n"));
    let row = "| subtarefa | feita | SUB-01: Recusa o vazio |";
    assert_eq!(read(&project, "registro.md").matches(row).count(), 1);
    prove(&project, "red", FAILS_SECOND, 0);
    let text = prove(&project, "green", PASSES, 0);
    assert_line(
        &text,
        &format!("Próximo: rodar {RED} antes de mudar a SUB-03"),
    );
    prove(&project, "red", "exit 1", 0);
    let text = prove(&project, "green", PASSES, 0);
    assert_line(&text, "Subtarefas: 3 de 3 prontas");
    assert_line(&text, "Próximo: vostok task check SPEC-001 TASK-01");
    let text = refused(&project, "red", FAILS, 1);
    assert_has(&text, "todas as subtarefas de SPEC-001/TASK-01 estão feitas; execute: vostok task check SPEC-001 TASK-01");
}

#[test]
fn ct11_failing_green_keeps_the_task_untouched() {
    let project = three();
    prove(&project, "red", FAILS, 0);
    let text = refused(&project, "green", FAILS, 3);
    assert_line(
        &text,
        "SPEC-001/TASK-01, SUB-01: ainda falha (código de saída 101)",
    );
    assert_line(&text, "Parar: a subtarefa continua aberta");
    assert_line(
        &text,
        &format!("Próximo: corrigir o código e rodar {GREEN}"),
    );
    let state = state(&project);
    for line in ["status: in_progress", "attempts: 0", "    status: red"] {
        assert_line(&state, line);
    }
}

#[test]
fn ct12_wrong_order_names_the_right_command() {
    let project = three();
    write_file(&project, "prova.sh", "echo rodou > rodou.txt\n");
    let refusal = |verb: &str, extra: &[&str], message: &str| {
        let mut args = vec!["task", "subtask", verb, "SPEC-001", "TASK-01"];
        args.extend_from_slice(extra);
        let (_, stderr) = exits(&project, &args, 1);
        assert_has(&stderr, message);
        assert!(!project.root().join("rodou.txt").exists(), "a prova rodou");
    };
    refusal(
        "green",
        &[],
        &format!("a falha da SUB-01 ainda não foi confirmada; execute: {RED}"),
    );
    refusal(
        "red",
        &["SUB-03"],
        &format!("SUB-03 não é a próxima; a próxima é a SUB-01: {RED}"),
    );
    refusal(
        "green",
        &["SUB-05"],
        &format!("SUB-05 não existe; a próxima é a SUB-01: {GREEN}"),
    );
    prove(&project, "red", FAILS, 0);
    prove(&project, "green", PASSES, 0);
    refusal(
        "red",
        &["SUB-01"],
        &format!("SUB-01 já está feita; a próxima é a SUB-02: {RED}"),
    );
}

#[test]
fn ct13_changed_test_is_accepted_and_shown() {
    const NOTE: &str = "o teste mudou depois da falha";
    let project = three();
    prove(&project, "red", FAILS, 0);
    write_file(&project, "tests/um.rs", "teste um mudado\n");
    let text = prove(&project, "green", PASSES, 0);
    assert_line(
        &text,
        "Aviso: o arquivo do teste mudou depois da falha confirmada",
    );
    assert_has(&state(&project), "test_changed: true");
    prove(&project, "red", FAILS_SECOND, 0);
    let text = prove(&project, "green", PASSES, 0);
    assert!(!text.contains("Aviso"), "{text}");
    assert_has(&state(&project), "test_changed: false");
    let text = show(&project, &[], 0);
    assert_line(
        &text,
        &format!("| SUB-01 | Recusa o vazio | concluída | falhou (101) | passou (0) | {NOTE} |"),
    );
    assert_eq!(text.matches(NOTE).count(), 1, "{text}");
}

#[test]
fn ct14_check_proof_may_already_pass() {
    let another = THIRD
        .replace("SUB-03", "SUB-02")
        .replace("Passos: 3", "Passos: 2, 3")
        .replace("prova.sh`", "prova.sh outra`");
    let first = THIRD
        .replace("SUB-03", "SUB-01")
        .replace("Passos: 3", "Passos: 1");
    let project = running_task(&format!("\n### Subtarefas\n\n{first}{another}"));
    let text = prove(&project, "red", PASSES, 0);
    assert_line(
        &text,
        "SPEC-001/TASK-01, SUB-01: a prova já passava antes (código de saída 0)",
    );
    prove(&project, "green", PASSES, 0);
    let text = prove(&project, "red", "exit 1", 0);
    assert_line(
        &text,
        "SPEC-001/TASK-01, SUB-02: resultado de antes gravado (código de saída 1)",
    );
    prove(&project, "green", PASSES, 0);
    let text = show(&project, &[], 0);
    assert_line(
        &text,
        "| SUB-01 | Texto da ajuda | concluída | passou (0) | passou (0) | já passava antes |",
    );
    assert_line(
        &text,
        "| SUB-02 | Texto da ajuda | concluída | falhou (1) | passou (0) | - |",
    );
}
