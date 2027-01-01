//! A subtarefa que não passa para e chama o usuário, o aval aponta a tarefa e o nível novo chega aos
//! projetos (SPEC-116, RF-13 a RF-15, CT-20 a CT-23, CB-15 e CB-16).

mod aval;
mod common;
mod quick_fixture;

use std::fs;
use std::path::Path;

use aval::snapshot;
use common::advancing::{criteria, ok, state_of, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::{vostok_at, Project};
use quick_fixture::{assert_has, assert_line, delivery_args, exits, quick_project, write_quick};
use serde_json::Value;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const SPEC_IDS: &[&str] = &["SPEC-001", "TASK-01"];
const QUICK_IDS: &[&str] = &["QT-001"];
const LOOPS: &str = "vostok/config/loops.yml";
const HIERARCHY: &str = "vostok/config/hierarchy.yml";
const SPEC_LOOPS: &str = "vostok/work/voltas/SPEC-001.md";
const LEVEL: &str = "  - kind: subtask\n    prefix: SUB\n    dir: tasks\n    scope: parent\n";
const HEAD: &str = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Um.\n2. Dois.\n";
const FAILS: &str = "echo 'tests/um.rs:3: falhou'; exit 101";
const PASSES: &str = "echo passou";
const AGENT: i32 = 3;
const USER: i32 = 4;

/// Roteiro com duas subtarefas; a prova da primeira recebe `argument`.
fn execution(argument: &str) -> String {
    let entry = |id: u8, proof: &str| {
        format!("- SUB-0{id}: Parte {id}\n  - Descrição: Faz.\n  - Teste: `. ./prova.sh {proof}`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: {id}\n")
    };
    format!(
        "{HEAD}\n### Subtarefas\n\n{}{}",
        entry(1, argument),
        entry(2, "dois")
    )
}

/// TASK-01 em execução, com o baseline coletado e duas subtarefas.
fn running() -> Project {
    let project = Project::new();
    write_file(&project, "a.txt", "um\n");
    write_file(&project, "tests/um.rs", "teste um\n");
    let spec = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
    let path = "vostok/work/specs/refined/SPEC-001-exemplo.md";
    write_file(&project, path, spec);
    for (name, text) in [
        ("estado.yml", state_of("TASK-01", "in_progress")),
        ("execucao.md", execution("um")),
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

fn running_quick() -> Project {
    let project = quick_project("in_progress");
    write_file(&project, "tests/um.rs", "teste um\n");
    write_quick(&project, "execucao.md", &execution("um"));
    ok(&project, &["task", "baseline", "QT-001"]);
    ok(&project, &["task", "adjust", "record-manual", "QT-001"]);
    project
}

/// Roda o comando com a prova trocada por `script`.
#[track_caller]
fn prove(project: &Project, call: (&str, &[&str]), script: &str, code: i32) -> String {
    write_file(project, "prova.sh", &format!("{script}\n"));
    let args = [&["task", "subtask", call.0], call.1, delivery_args(call.0)].concat();
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

/// Pede a falha com um teste que já passa, `times` vezes; devolve a última saída.
#[track_caller]
fn refuse(project: &Project, ids: &[&str], times: usize, code: i32) -> String {
    let mut last = String::new();
    for _ in 0..times {
        last = prove(project, ("red", ids), PASSES, code);
    }
    last
}

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn exists(project: &Project, path: &str) -> bool {
    project.root().join(path).exists()
}

#[test]
fn ct20_fourth_refusal_in_a_row_stops_for_the_user() {
    let project = running();
    refuse(&project, SPEC_IDS, 3, AGENT);
    assert!(!exists(&project, SPEC_LOOPS), "volta antes do limite");
    let text = refuse(&project, SPEC_IDS, 1, USER);
    for line in [
        "## Voltas detectadas",
        "- subtarefa-repetida em TASK-01/SUB-01: 4 de 3",
        "Parar: a SUB-01 foi recusada 4 vezes seguidas (limite 3)",
        "Próximo: mostrar a saída ao usuário e, com a decisão dele, ajustar a prova (skill adjust-task) ou rodar de novo vostok task subtask red SPEC-001 TASK-01",
    ] {
        assert_line(&text, line);
    }
    let table = read(&project, SPEC_LOOPS);
    let rows = table
        .lines()
        .filter(|line| line.contains("| subtarefa-repetida | TASK-01/SUB-01 |"));
    let rows: Vec<&str> = rows.collect();
    assert_eq!(rows.len(), 1, "{table}");
    assert!(rows[0].ends_with("| 4 | 3 | não |"), "{table}");
    let state = read(&project, &format!("{TASK_DIR}/estado.yml"));
    for line in ["status: in_progress", "attempts: 0"] {
        assert_line(&state, line);
    }
}

#[test]
fn ct20_json_carries_the_user_code() {
    let project = running();
    refuse(&project, SPEC_IDS, 3, AGENT);
    let ids = [SPEC_IDS, &["--json"]].concat();
    let text = refuse(&project, &ids, 1, USER);
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["codigo"], 4);
    let reason = "a SUB-01 foi recusada 4 vezes seguidas (limite 3)";
    assert_eq!(json["parar"], reason);
}

#[test]
fn ct20_accepted_proof_restarts_the_count() {
    let project = running();
    refuse(&project, SPEC_IDS, 3, AGENT);
    prove(&project, ("red", SPEC_IDS), FAILS, 0);
    for _ in 0..3 {
        prove(&project, ("green", SPEC_IDS), FAILS, AGENT);
    }
    assert!(!exists(&project, SPEC_LOOPS), "a contagem não recomeçou");
    prove(&project, ("green", SPEC_IDS), FAILS, USER);
}

#[test]
fn ct20_changed_proof_restarts_the_count() {
    let project = running();
    refuse(&project, SPEC_IDS, 3, AGENT);
    let path = format!("{TASK_DIR}/execucao.md");
    write_file(&project, &path, &execution("outra"));
    let record = ["task", "adjust", "record", "SPEC-001", "TASK-01", "prova"];
    ok(&project, &record);
    refuse(&project, SPEC_IDS, 3, AGENT);
    refuse(&project, SPEC_IDS, 1, USER);
}

#[test]
fn cb16_zero_limit_neither_counts_nor_warns() {
    let project = running();
    let on = read(&project, LOOPS);
    let off = on.replace("subtarefa-repetida: 3", "subtarefa-repetida: 0");
    assert_ne!(off, on);
    write_file(&project, LOOPS, &off);
    refuse(&project, SPEC_IDS, 5, AGENT);
    assert!(!exists(&project, SPEC_LOOPS), "volta com o sinal desligado");
    let counters = project.root().join("vostok/.state/loops/SPEC-001.json");
    let counted = fs::read_to_string(counters).unwrap_or_default();
    assert!(!counted.contains("subtarefa-repetida"), "{counted}");
    write_file(&project, LOOPS, &on);
    refuse(&project, SPEC_IDS, 3, AGENT);
}

#[test]
fn ct21_quick_task_is_counted_and_listed() {
    let project = running_quick();
    let status = |id: &str, code: i32| {
        let (stdout, stderr) = exits(&project, &["loops", "status", id], code);
        format!("{stdout}{stderr}")
    };
    assert_line(&status("QT-001", 0), "Nenhuma volta registrada na QT-001.");
    refuse(&project, QUICK_IDS, 3, AGENT);
    refuse(&project, QUICK_IDS, 1, USER);
    assert_line(
        &status("QT-001", 0),
        "| subtarefa-repetida | QT-001/SUB-01 | 1 | 4 | 3 | não |",
    );
    let text = status("QT-x", 1);
    assert_has(&text, "escopo inválido: QT-x");
    assert_has(&text, "de uma tarefa avulsa, como QT-001");
}

#[test]
fn ct22_aval_for_a_subtask_points_to_the_task() {
    let project = running();
    let before = snapshot(&project);
    let refused = |verb: &str| {
        for (id, task) in [
            ("SUB-01", "o ID da tarefa, como SPEC-NNN/TASK-NN ou QT-NNN"),
            ("TASK-01/SUB-01", "TASK-01"),
            ("SPEC-001/TASK-01/SUB-01", "SPEC-001/TASK-01"),
            ("QT-001/SUB-01", "QT-001"),
        ] {
            let mut args = vec!["conduct", verb, id, "--ate", "done"];
            if verb == "grant" {
                args.extend(["--versao", "0123456789ab", "--motivo", "conduza"]);
            }
            let (stdout, stderr) = exits(&project, &args, 1);
            let text = format!("{stdout}{stderr}");
            let expected = format!("o aval é da tarefa, não da subtarefa; use {task}");
            assert!(text.lines().any(|line| line.ends_with(&expected)), "{text}");
        }
        assert_eq!(snapshot(&project), before);
    };
    refused("propose");
    refused("grant");
    let old = without_level(&read(&project, HIERARCHY));
    write_file(&project, HIERARCHY, &old);
    refused("propose");
}

/// O mapa de níveis como era antes da subtarefa.
fn without_level(content: &str) -> String {
    let old = content.replace(LEVEL, "");
    assert_ne!(old, content, "o nível não está no arquivo");
    old
}

/// Roda o comando com o harness instalado em `root` e devolve a saída.
fn installed(root: &Path, args: &[&str]) -> String {
    let output = vostok_at(root).args(args).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    println!("\n$ vostok {}\n{text}", args.join(" "));
    assert!(output.status.success(), "{args:?}");
    text
}

#[test]
fn ct23_update_adds_the_level_last_once() {
    const LINE: &str = "Configuração: hierarchy.yml: nível subtask acrescentado";
    let folder = tempfile::TempDir::new().unwrap();
    let root = folder.path();
    let hierarchy = || fs::read_to_string(root.join(HIERARCHY)).unwrap();
    installed(root, &["init", "--yes", "--tools", "codex"]);
    let packaged = hierarchy();
    installed(root, &["update"]);
    assert_eq!(hierarchy(), packaged);
    let old = without_level(&packaged).replace("max_depth: 5", "# nosso\nmax_depth: 4");
    fs::write(root.join(HIERARCHY), &old).unwrap();
    assert_line(&installed(root, &["update"]), LINE);
    let expected = old.replace("# nosso\n", &format!("{LEVEL}# nosso\n"));
    assert_eq!(hierarchy(), expected);
    assert!(!installed(root, &["update"]).contains(LINE));
    assert_eq!(hierarchy(), expected);
}

#[test]
fn ct23_cycle_works_without_the_level() {
    let project = running();
    let old = without_level(&read(&project, HIERARCHY));
    write_file(&project, HIERARCHY, &old);
    prove(&project, ("red", SPEC_IDS), FAILS, 0);
    let text = prove(&project, ("green", SPEC_IDS), PASSES, 0);
    assert_line(&text, "Subtarefas: 1 de 2 prontas");
}
