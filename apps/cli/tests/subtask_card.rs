//! A ficha de uma subtarefa no `show`, no briefing e no `green` (SPEC-136, RF-07, RF-14 e RF-15,
//! CT-09, CT-18, CT-19 e CB-02).

mod common;
mod quick_fixture;

use common::advancing::{criteria, ok, verification, PASSING, RECORD, TESTS_PROOF};
use common::detail_fixture::write_file;
use common::Project;
use quick_fixture::{assert_has, assert_line, delivery_args, exits};
use serde_json::Value;
use vostok::commands::subtask::store::{self, Status};

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const STATE: &str = "id: TASK-01\nspec: SPEC-001\nstatus: in_progress\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n";
const HEAD: &str = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Decisões\n\n| Decisão | Motivo |\n|---|---|\n| Manter | Basta |\n";
const FIRST: &str = "- SUB-01: Recusa o vazio\n  - Descrição: Recusa.\n  - Teste: `. ./prova.sh tests/um.rs`\n  - Arquivos do teste: `tests/um.rs`\n  - Passos: 1\n";
const SECOND: &str = "- SUB-02: Aceita o cheio\n  - Descrição: Aceita.\n  - Teste: `. ./prova.sh tests/dois.rs`\n  - Arquivos do teste: `tests/dois.rs`\n  - Passos: 2\n";
const THIRD: &str = "- SUB-03: Texto da ajuda\n  - Descrição: Explica.\n  - Prova: `. ./prova.sh`\n  - Motivo: texto, sem teste possível\n  - Passos: 3\n";
const FAILS: &str = "echo 'tests/um.rs:3: falhou'; exit 101";
const FAILS_SECOND: &str = "echo 'tests/dois.rs:3: falhou'; exit 101";
const PASSES: &str = "echo passou";
const RED: &str = "vostok task subtask red SPEC-001 TASK-01";

/// Texto longo, para o corte do briefing ser visível no tamanho.
fn long(name: &str) -> String {
    format!("{name}: {}fim.", "detalhe ".repeat(40))
}

fn second_step() -> String {
    format!(
        "2. {}\n   - subitem a\n   - subitem b\n\n   ```text\n9. dentro\n   ```",
        long("Dois")
    )
}

fn execution() -> String {
    format!(
        "{HEAD}\n### Passos\n\n1. {}\n{}\n3. {}\n\n### Subtarefas\n\n{FIRST}{SECOND}{THIRD}",
        long("Um"),
        second_step(),
        long("Três")
    )
}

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

/// Roda o comando com a prova trocada por `script`; `extra` vai depois dos IDs.
#[track_caller]
fn prove(project: &Project, verb: &str, extra: &[&str], script: &str) -> String {
    write_file(project, "prova.sh", &format!("{script}\n"));
    let ids = ["task", "subtask", verb, "SPEC-001", "TASK-01"];
    let args = [&ids[..], delivery_args(verb), extra].concat();
    exits(project, &args, 0).0
}

#[track_caller]
fn show(project: &Project, extra: &[&str]) -> String {
    let args = [&["task", "subtask", "show", "SPEC-001", "TASK-01"], extra].concat();
    exits(project, &args, 0).0
}

#[track_caller]
fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Todas as partes do briefing, numa saída só.
#[track_caller]
fn brief(project: &Project) -> String {
    let args = ["task", "brief", "SPEC-001", "TASK-01"];
    let mut text = exits(project, &args, 0).0;
    let mut part = 2;
    while text.contains(&format!("TASK-01 --parte {part}")) {
        let number = part.to_string();
        let extra = ["--parte", number.as_str()];
        text.push_str(&exits(project, &[&args[..], &extra].concat(), 0).0);
        part += 1;
    }
    text
}

/// A ficha de uma subtarefa com teste, como o `show` e o `green` a imprimem.
fn card(title: &str, status: &str, description: &str, step: &str, file: &str, end: &str) -> String {
    format!("### {title}\n\nStatus: {status}\nDescrição: {description}\n\nPassos:\n{step}\n\nTeste: . ./prova.sh {file}\nArquivos do teste: {file}\n{end}\n")
}

#[test]
fn ct09_card_shows_every_field_and_only_its_steps() {
    let project = three();
    let text = show(&project, &["SUB-02"]);
    let pending = card(
        "SUB-02: Aceita o cheio",
        "pendente",
        "Aceita.",
        &second_step(),
        "tests/dois.rs",
        "Antes: -\nDepois: -\nEntrega: -",
    );
    assert_has(&text, &pending);
    for absent in ["Um: detalhe", "Três: detalhe", "| SUB-02 |"] {
        assert!(!text.contains(absent), "{text}");
    }
    prove(&project, "red", &[], FAILS);
    prove(&project, "green", &[], PASSES);
    let done = card(
        "SUB-01: Recusa o vazio",
        "concluída",
        "Recusa.",
        &format!("1. {}", long("Um")),
        "tests/um.rs",
        "Antes: falhou (101)\nDepois: passou (0)\nEntrega: Entrega a parte.",
    );
    assert_has(&show(&project, &["SUB-01"]), &done);
    let third = show(&project, &["SUB-03"]);
    assert_has(
        &third,
        "Prova: . ./prova.sh\nMotivo: texto, sem teste possível\nAntes: -",
    );
    let value = json_of(&show(&project, &["SUB-02", "--json"]));
    let expected = format!(
        "{}\n- subitem a\n- subitem b\n\n```text\n9. dentro\n```",
        long("Dois")
    );
    assert_eq!(
        value["subtarefas"][0]["passos"],
        serde_json::json!([expected])
    );
}

/// Confere que o briefing traz só o passo e a ficha da subtarefa da vez.
#[track_caller]
fn assert_cut(text: &str, done: usize, statuses: [&str; 3], current: &str) {
    assert_line(text, &format!("Prontas: {done} de 3"));
    for (title, status) in [
        "SUB-01: Recusa o vazio",
        "SUB-02: Aceita o cheio",
        "SUB-03: Texto da ajuda",
    ]
    .iter()
    .zip(statuses)
    {
        assert_line(text, &format!("- {title} ({status})"));
    }
    for name in ["Um", "Dois", "Três"] {
        let shown = text.contains(&format!("{name}: detalhe"));
        assert_eq!(shown, name == current, "passo {name}:\n{text}");
    }
    for absent in ["### Subtarefas", "### Passos"] {
        assert!(!text.contains(absent), "{text}");
    }
    for kept in [
        "### Decisões",
        "| Manter | Basta |",
        "### Mudar",
        "### Verificação",
    ] {
        assert_has(text, kept);
    }
}

#[test]
fn ct18_brief_carries_only_the_current_subtask() {
    let project = three();
    let start = brief(&project);
    assert_cut(&start, 0, ["em execução", "pendente", "pendente"], "Um");
    assert_has(&start, "### SUB-01: Recusa o vazio\n\nStatus: em execução");
    prove(&project, "red", &[], FAILS);
    prove(&project, "green", &[], PASSES);
    let middle = brief(&project);
    assert_cut(&middle, 1, ["concluída", "em execução", "pendente"], "Dois");
    prove(&project, "red", &[], FAILS_SECOND);
    let confirmed = brief(&project);
    assert_cut(
        &confirmed,
        1,
        ["concluída", "em execução", "pendente"],
        "Dois",
    );
    assert_has(&confirmed, "Antes: falhou (101)\nDepois: -");
    prove(&project, "green", &[], PASSES);
    prove(&project, "red", &[], "exit 1");
    prove(&project, "green", &[], PASSES);
    let whole = brief(&project);
    for part in [
        "### Passos",
        "### Subtarefas",
        "Um: detalhe",
        "Dois: detalhe",
        "Três: detalhe",
        "Prontas: 3 de 3",
        "- SUB-03: Texto da ajuda (concluída)",
        "Próximo: vostok task check SPEC-001 TASK-01",
    ] {
        assert_has(&whole, part);
    }
    assert!(!whole.contains("### SUB-0"), "{whole}");
    for cut in [start, middle, confirmed] {
        assert!(cut.len() < whole.len(), "{} >= {}", cut.len(), whole.len());
    }
}

#[test]
fn ct19_green_shows_the_next_card() {
    let project = three();
    prove(&project, "red", &[], FAILS);
    let text = prove(&project, "green", &[], PASSES);
    assert_has(&text, "### SUB-02: Aceita o cheio\n\nStatus: em execução");
    assert_line(
        &text,
        &format!("Próximo: escrever o teste da SUB-02 e rodar {RED}"),
    );
    prove(&project, "red", &[], FAILS_SECOND);
    let value = json_of(&prove(&project, "green", &["--json"], PASSES));
    assert_eq!(value["proxima"]["id"], "SUB-03");
    assert_eq!(value["proxima"]["estado"], "in_progress");
    prove(&project, "red", &[], "exit 1");
    let last = prove(&project, "green", &[], PASSES);
    assert!(!last.contains("### SUB-"), "{last}");
    assert_line(&last, "Próximo: vostok task check SPEC-001 TASK-01");

    let other = three();
    prove(&other, "red", &[], FAILS);
    let value = json_of(&prove(&other, "green", &["--json"], PASSES));
    assert_eq!(value["proxima"]["id"], "SUB-02");
    prove(&other, "red", &[], FAILS_SECOND);
    prove(&other, "green", &[], PASSES);
    prove(&other, "red", &[], "exit 1");
    let value = json_of(&prove(&other, "green", &["--json"], PASSES));
    assert_eq!(value.get("proxima"), None);
}

#[test]
fn cb02_old_done_subtask_has_no_delivery() {
    let project = three();
    let folder = project.root().join(TASK_DIR);
    let mut items = store::load(&folder).unwrap();
    items[0].record.status = Status::Done;
    store::save(&folder, &items).unwrap();
    assert_line(
        &show(&project, &["SUB-01"]),
        "Entrega: sem entrega registrada",
    );
    let value = json_of(&show(&project, &["SUB-01", "--json"]));
    assert_eq!(value["subtarefas"][0]["entrega"], Value::Null);
}

#[test]
fn repeated_step_number_keeps_both_texts() {
    let project = three();
    let text = execution().replacen("1. Um", "1. Primeiro.\n1. Um", 1);
    write_file(&project, &format!("{TASK_DIR}/execucao.md"), &text);
    let expected = format!("Passos:\n1. Primeiro.\n1. {}\n\nTeste:", long("Um"));
    assert_has(&show(&project, &["SUB-01"]), &expected);
    assert_has(&brief(&project), &expected);
}
