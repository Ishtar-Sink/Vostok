//! A frase de entrega do `vostok task subtask green`: recusas, gravação e o que a apaga
//! (SPEC-136, RF-05 e RF-06, CT-05 a CT-08).

mod common;
mod quick_fixture;

use common::advancing::{criteria, ok, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, exits};
use serde_json::Value;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const STATE: &str = "id: TASK-01\nspec: SPEC-001\nstatus: in_progress\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n";
const STEPS: &str =
    "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Um.\n2. Dois.\n3. Três.\n";
const FIRST: &str = "- SUB-01: Recusa o vazio\n  - Descrição: Recusa.\n  - Teste: `. ./prova.sh tests/um.rs`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: 1\n";
const SECOND: &str = "- SUB-02: Aceita o cheio\n  - Descrição: Aceita.\n  - Teste: `. ./prova.sh tests/dois.rs`\n  - Arquivos do teste: `tests/dois.rs`\n  - Passos: 2\n";
const THIRD: &str = "- SUB-03: Texto da ajuda\n  - Descrição: Explica.\n  - Prova: `. ./prova.sh`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";
const FAILS: &str = "echo 'tests/um.rs:3: falhou'; exit 101";
const FAILS_SECOND: &str = "echo 'tests/dois.rs:3: falhou'; exit 101";
const PASSES: &str = "echo passou";
const GREEN: &str = "vostok task subtask green SPEC-001 TASK-01 --delivery \"<frase>\"";
const PHRASE: &str = "Recusa o \"vazio\": não há ação.";

/// Tarefa em execução, com o baseline coletado e as três subtarefas.
fn three() -> Project {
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
        ("execucao.md", execution()),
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

fn execution() -> String {
    format!("{STEPS}\n### Subtarefas\n\n{FIRST}{SECOND}{THIRD}")
}

fn state(project: &Project) -> String {
    std::fs::read_to_string(project.root().join(TASK_DIR).join("estado.yml")).unwrap()
}

/// Roda o comando com a prova trocada por `script`; `extra` vai depois dos IDs.
#[track_caller]
fn prove(project: &Project, verb: &str, extra: &[&str], script: &str, code: i32) -> String {
    write_file(project, "prova.sh", &format!("{script}\n"));
    let args = [&["task", "subtask", verb, "SPEC-001", "TASK-01"], extra].concat();
    let (stdout, stderr) = exits(project, &args, code);
    format!("{stdout}{stderr}")
}

#[track_caller]
fn red(project: &Project, script: &str) {
    prove(project, "red", &[], script, 0);
}

#[track_caller]
fn green(project: &Project, phrase: &str) {
    prove(project, "green", &["--delivery", phrase], PASSES, 0);
}

#[track_caller]
fn shown(project: &Project) -> Vec<Value> {
    let args = ["task", "subtask", "show", "SPEC-001", "TASK-01", "--json"];
    let (stdout, _) = exits(project, &args, 0);
    let value: Value = serde_json::from_str(&stdout).unwrap();
    value["subtarefas"].as_array().unwrap().clone()
}

#[test]
fn ct05_green_without_a_valid_phrase_runs_nothing() {
    let project = three();
    red(&project, FAILS);
    let before = state(&project);
    let long = "é".repeat(201);
    let cases: [(Option<&str>, &str); 4] = [
        (
            None,
            "falta --delivery: diga em uma frase o que a SUB-01 entregou",
        ),
        (
            Some(""),
            "--delivery vazia (0 caracteres); escreva uma frase de até 200 caracteres",
        ),
        (
            Some("a\nb"),
            "--delivery tem mais de uma linha ou um caractere de controle (3 caracteres recebidos); junte a frase numa linha",
        ),
        (
            Some(long.as_str()),
            "--delivery tem 201 caracteres (máximo: 200); encurte a frase",
        ),
    ];
    for (phrase, problem) in cases {
        let extra = phrase.map_or(Vec::new(), |phrase| vec!["--delivery", phrase]);
        let text = prove(&project, "green", &extra, "echo rodou > rodou.txt", 1);
        assert_has(&text, &format!("{problem}; execute: {GREEN}"));
        assert!(!project.root().join("rodou.txt").exists(), "{text}");
        assert_eq!(state(&project), before);
    }
    green(&project, &"é".repeat(200));
}

#[test]
fn ct06_phrase_is_saved_and_the_next_starts() {
    let project = three();
    red(&project, FAILS);
    green(&project, PHRASE);
    let items = shown(&project);
    assert_eq!(items[1]["estado"], "in_progress");
    assert_eq!(items[1]["entrega"], Value::Null);
    red(&project, FAILS_SECOND);
    green(&project, PHRASE);
    red(&project, "exit 1");
    let refused = prove(&project, "green", &[], PASSES, 1);
    assert_has(&refused, "falta --delivery");
    green(&project, PHRASE);
    let items = shown(&project);
    for item in &items {
        assert_eq!(item["entrega"], PHRASE);
        for moment in ["iniciada_em", "concluida_em"] {
            assert!(item[moment].as_str().unwrap().starts_with("20"), "{item}");
        }
    }
    assert_eq!(items[0]["comando"], ". ./prova.sh tests/um.rs");
    assert_eq!(items[0]["motivo"], Value::Null);
    assert_eq!(items[2]["comando"], ". ./prova.sh");
    assert_eq!(items[2]["motivo"], "texto, sem teste possível");
}

#[test]
fn ct07_failing_test_does_not_save_the_phrase() {
    let project = three();
    red(&project, FAILS);
    let before = state(&project);
    prove(&project, "green", &["--delivery", PHRASE], FAILS, 3);
    assert_eq!(state(&project), before);
    assert_eq!(shown(&project)[0]["entrega"], Value::Null);
}

#[test]
fn ct08_changed_proof_reopens_without_the_old_delivery() {
    let project = three();
    red(&project, FAILS);
    green(&project, PHRASE);
    red(&project, FAILS_SECOND);
    green(&project, PHRASE);
    let changed = execution()
        .replace("sh tests/um.rs`", "sh tests/um.rs novo`")
        .replace("Descrição: Aceita.", "Descrição: Aceita o texto cheio.");
    write_file(&project, &format!("{TASK_DIR}/execucao.md"), &changed);
    let adjust = ["task", "adjust"];
    let ids = ["SPEC-001", "TASK-01"];
    exits(&project, &[&adjust[..], &["validate"], &ids].concat(), 0);
    let record = [&adjust[..], &["record"], &ids, &["muda a prova"]].concat();
    exits(&project, &record, 0);
    let items = shown(&project);
    assert_eq!(items[0]["estado"], "in_progress");
    assert_eq!(items[0]["entrega"], Value::Null);
    assert_eq!(items[1]["estado"], "done");
    assert_eq!(items[1]["entrega"], PHRASE);
}
