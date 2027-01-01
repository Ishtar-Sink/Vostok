//! `vostok task subtask` na tarefa avulsa: o mesmo ciclo só com o ID dela, e o que acontece fora de
//! hora (SPEC-116, RF-14, CT-12, CT-21, CB-04, CB-05, CB-08 e CB-09).

mod common;
mod quick_fixture;

use common::advancing::ok;
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{
    assert_has, assert_line, delivery_args, exits, quick_project, read_quick, set_status, state,
    write_quick,
};
use serde_json::Value;

const STEPS: &str = "### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Um.\n2. Dois.\n";
const LIST: &str = "\n### Subtarefas\n\n- SUB-01: Recusa o vazio\n  - Descrição: Faz.\n  - Teste: `. ./prova.sh tests/um.rs`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: 1\n- SUB-02: Aceita o cheio\n  - Descrição: Faz.\n  - Teste: `. ./prova.sh tests/dois.rs`\n  - Arquivos do teste: `tests/dois.rs`\n  - Passos: 2\n";
const FAILS: &str = "echo 'tests/um.rs:3: falhou'; exit 101";
const PASSES: &str = "echo passou";
const STATE_FILE: &str = "vostok/work/tasks/QT-001/estado.yml";

/// A avulsa em execução, com o baseline coletado e a lista dada.
fn running(list: &str) -> Project {
    let project = quick_project("in_progress");
    write_file(&project, "tests/um.rs", "teste um\n");
    write_file(&project, "tests/dois.rs", "teste dois\n");
    write_quick(&project, "execucao.md", &format!("{STEPS}{list}"));
    ok(&project, &["task", "baseline", "QT-001"]);
    // O `README.md` nasce no baseline e, na avulsa, conta como texto da tarefa.
    ok(&project, &["task", "adjust", "record-manual", "QT-001"]);
    project
}

#[track_caller]
fn subtask(project: &Project, args: &[&str], code: i32) -> String {
    let args = [&["task", "subtask"], args].concat();
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

/// Roda o comando com a prova trocada por `script`.
#[track_caller]
fn prove(project: &Project, verb: &str, script: &str, code: i32) -> String {
    write_file(project, "prova.sh", &format!("{script}\n"));
    let args = [&[verb, "QT-001"][..], delivery_args(verb)].concat();
    subtask(project, &args, code)
}

/// Saída gravada da prova da única subtarefa que tem saídas.
fn saved(project: &Project, name: &str) -> Option<String> {
    let folder = project
        .root()
        .join("vostok/work/tasks/QT-001/evidencias/validation/subtasks");
    let entries = std::fs::read_dir(folder).ok()?;
    entries
        .filter_map(|entry| std::fs::read_to_string(entry.unwrap().path().join(name)).ok())
        .next()
}

#[test]
fn ct21_quick_task_runs_the_same_cycle() {
    let project = running(LIST);
    let text = subtask(&project, &["show", "QT-001"], 0);
    assert_line(&text, "### Subtarefas: QT-001");
    assert_line(
        &text,
        "Próximo: escrever o teste da SUB-01 e rodar vostok task subtask red QT-001",
    );
    let text = prove(&project, "red", FAILS, 0);
    assert_line(
        &text,
        "QT-001, SUB-01: falha confirmada (código de saída 101)",
    );
    let text = prove(&project, "green", PASSES, 0);
    assert_line(&text, "QT-001, SUB-01: feita (código de saída 0)");
    let row = "| subtarefa | feita | SUB-01: Recusa o vazio |";
    assert_has(&read_quick(&project, "registro.md"), row);
    write_file(
        &project,
        "prova.sh",
        "echo 'tests/dois.rs: falhou'; exit 1\n",
    );
    let text = subtask(&project, &["red", "QT-001", "SUB-02"], 0);
    assert_line(
        &text,
        "QT-001, SUB-02: falha confirmada (código de saída 1)",
    );
    let json = subtask(&project, &["show", "QT-001", "--json"], 0);
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        (&json["tarefa"], &json["atual"]),
        (&"QT-001".into(), &"SUB-02".into())
    );
}

#[test]
fn ct21_other_commands_still_refuse_two_ids() {
    let project = running(LIST);
    for other in ["TASK-01", "SUB-01"] {
        let (_, stderr) = exits(&project, &["task", "load", "QT-001", other], 1);
        assert_has(&stderr, "a tarefa avulsa QT-001 recebe só o ID dela");
    }
    let text = subtask(&project, &["show", "QT-001", "TASK-01"], 1);
    assert_has(
        &text,
        "a tarefa avulsa QT-001 recebe só o ID dela, sem TASK-01",
    );
}

#[test]
fn ct12_task_out_of_execution_names_what_is_missing() {
    let project = running(LIST);
    let blocked = |fix: &str| {
        for verb in ["red", "green"] {
            let text = prove(&project, verb, "echo rodou > rodou.txt", 1);
            assert_has(&text, fix);
        }
        assert!(!project.root().join("rodou.txt").exists(), "a prova rodou");
        let next = fix
            .split_once("; ")
            .unwrap()
            .1
            .trim_start_matches("execute: ");
        let text = subtask(&project, &["show", "QT-001"], 0);
        assert_line(&text, &format!("Próximo: {next}"));
    };
    let reopen = "reabra-a com um ajuste (skill adjust-task)";
    for (status, fix) in [
        ("approved", "execute: vostok task start QT-001"),
        ("queued", "execute: vostok task begin QT-001"),
        (
            "blocked",
            "com a decisão do usuário, execute: vostok task resume QT-001",
        ),
        (
            "pending",
            "peça a aprovação ao usuário (skill approve-task)",
        ),
        ("executed", reopen),
        ("validating", reopen),
        ("awaiting_review", reopen),
        ("done", "nada a fazer"),
        ("cancelled", "nada a fazer"),
    ] {
        set_status(&project, status);
        blocked(&format!(
            "a tarefa QT-001 está com status '{status}'; {fix}"
        ));
    }
    set_status(&project, "in_progress");
    write_quick(
        &project,
        "execucao.md",
        &format!("{STEPS}\nTexto novo.\n{LIST}"),
    );
    blocked(
        "a tarefa QT-001 tem edição sem registro; execute: vostok task adjust record-manual QT-001",
    );
    let baseline = "vostok/work/tasks/QT-001/evidencias/baseline";
    std::fs::remove_dir_all(project.root().join(baseline)).unwrap();
    blocked("o baseline de QT-001 não foi coletado; execute: vostok task baseline QT-001");
}

#[test]
fn green_refuses_a_deleted_test_file() {
    let project = running(LIST);
    prove(&project, "red", FAILS, 0);
    std::fs::remove_file(project.root().join("tests/um.rs")).unwrap();
    let before = state(&project);
    let text = prove(&project, "green", PASSES, 1);
    assert_has(&text, "o arquivo do teste não existe: tests/um.rs");
    assert_eq!(state(&project), before);
}

#[test]
fn cb04_killed_command_leaves_the_state_whole() {
    let project = running(LIST);
    let before = state(&project);
    // O pai do bash da prova é o vostok que faz o trabalho. Quem o abriu, para limitar a saída, sai
    // com erro e sem texto; uma recusa comum traria a mensagem.
    let script = "echo 'tests/um.rs:3: falhou'; kill -KILL $PPID; exit 101\n";
    write_file(&project, "prova.sh", script);
    let args = ["task", "subtask", "red", "QT-001"];
    let killed = project.vostok().args(args).output().unwrap();
    assert!(!killed.status.success(), "{killed:?}");
    assert!(
        killed.stdout.is_empty() && killed.stderr.is_empty(),
        "{killed:?}"
    );
    assert_eq!(state(&project), before);
    assert_eq!(saved(&project, "before.out"), None);
    prove(&project, "red", FAILS, 0);
    assert_has(&state(&project), "status: red");
}

#[test]
fn cb05_red_again_updates_or_keeps_the_failure() {
    let project = running(LIST);
    prove(&project, "red", FAILS, 0);
    prove(&project, "red", "echo 'tests/um.rs: outra'; exit 7", 0);
    let updated = state(&project);
    assert_has(&updated, "before_exit: 7");
    prove(&project, "red", PASSES, 3);
    assert_eq!(state(&project), updated);
    let kept = saved(&project, "before.out");
    assert_eq!(kept.as_deref(), Some("tests/um.rs: outra\n"));
    assert_eq!(saved(&project, "refused.out").as_deref(), Some("passou\n"));
}

#[test]
fn cb09_task_without_subtasks() {
    let project = running("");
    let text = subtask(&project, &["show", "QT-001"], 0);
    assert_line(&text, "A tarefa QT-001 não tem subtarefas.");
    let json = subtask(&project, &["show", "QT-001", "--json"], 0);
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        (&json["total"], &json["atual"], &json["subtarefas"]),
        (&0.into(), &Value::Null, &Value::Array(Vec::new()))
    );
    for verb in ["red", "green"] {
        let text = subtask(&project, &[verb, "QT-001"], 1);
        assert_has(
            &text,
            "a tarefa QT-001 não tem subtarefas; siga os passos do roteiro",
        );
    }
}

#[test]
fn refusal_shows_only_the_end_of_a_long_output() {
    let project = running(LIST);
    let script =
        "seq 1 2000 | sed 's/^/linha /'; printf 'x%.0s' $(seq 1 5000); echo; echo fim; exit 1";
    let text = prove(&project, "red", script, 3);
    let shown: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("    "))
        .collect();
    assert_eq!(shown.len(), 30);
    assert_eq!(shown[0], "    linha 1973");
    assert_eq!(shown[28], format!("    {}…", "x".repeat(200)));
    assert_eq!(shown[29], "    fim");
    let path = text
        .lines()
        .find_map(|line| line.strip_prefix("Saída completa: "))
        .unwrap();
    let full = std::fs::read_to_string(project.root().join(path)).unwrap();
    assert!(path.ends_with("/refused.out"), "{path}");
    assert!(full.starts_with("linha 1\nlinha 2\n"));
    assert_has(&full, &"x".repeat(5000));
}

#[test]
fn state_changed_during_the_proof_is_refused() {
    let project = running(LIST);
    prove(&project, "red", FAILS, 0);
    let script = format!(
        "sed 's/before_exit: 101/before_exit: 7/' {STATE_FILE} > novo.yml; mv novo.yml {STATE_FILE}"
    );
    let text = prove(&project, "green", &script, 1);
    assert_has(
        &text,
        "a SUB-01 mudou durante a execução; nada foi gravado; rode de novo",
    );
    let state = state(&project);
    assert_has(&state, "before_exit: 7");
    assert_has(&state, "status: red");
    assert_eq!(saved(&project, "after.out"), None);
}
