//! Cabeçalho de log com comando em várias linhas e `Oráculo` fora da configuração (SPEC-110).

mod common;

use common::detail_fixture::{fill_task, two_roots_project, write_file};
use common::task_format::set_format;
use common::Project;

const TASK: &str = "TASK-01";
const FIRST: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const CHECK: [&str; 5] = ["task", "oracle", "check", "SPEC-001", TASK];
const VALIDATE: [&str; 5] = ["task", "adjust", "validate", "SPEC-001", TASK];
const CONFIG_ITEM: &str = "  - Oráculo\n";

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
#[track_caller]
fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let output = project.vostok().args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = output.status.code().unwrap();
    println!("\n$ vostok {}\n{text}código: {actual}", args.join(" "));
    assert_eq!(actual, code, "{args:?}\n{text}");
    text
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

fn planned(evidences: &str) -> Project {
    let project = two_roots_project();
    fill_task(&project, TASK, "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, "SPEC-001/TASK-01", true);
    println!("\nevidências:\n{evidences}");
    write_file(
        &project,
        &format!("{FIRST}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n{evidences}"),
    );
    project
}

/// Log como o gravado para um comando que continua na linha seguinte: o cabeçalho tem 6 linhas.
fn log_file(project: &Project, continuation: &str, body: &str) {
    let log = format!("$ cargo test \\\n  {continuation}\n# data: x\n# commit: -\n# código de saída: 0\n\n{body}\n");
    println!("log:\n{log}");
    write_file(project, &format!("{FIRST}/evidencias/log.txt"), &log);
}

#[test]
fn rf02_multiline_command_keeps_the_exit_code() {
    let project = planned("- `log.txt` (automática): `true`\n  - Testes: `soma`\n");
    log_file(&project, "--test calc", "test soma ... ok");
    let text = expect(&project, &CHECK, 0);
    assert_has(&text, "EV-01 log.txt: passou (testes).");
}

#[test]
fn rf03_text_only_in_the_command_continuation_does_not_pass() {
    let project =
        planned("- `log.txt` (automática): `true`\n  - Trecho: `total 1`\n  - Falha: `ESTOUROU`\n");
    log_file(&project, "total 1", "nada");
    let text = expect(&project, &CHECK, 3);
    assert_has(&text, "o Trecho não apareceu: `total 1`.");

    log_file(&project, "ESTOUROU", "total 1");
    let text = expect(&project, &CHECK, 0);
    assert_has(&text, "EV-01 log.txt: passou (texto).");

    log_file(&project, "ESTOUROU", "total 1\nESTOUROU");
    let text = expect(&project, &CHECK, 3);
    assert_has(&text, "a Falha apareceu na linha 8: `ESTOUROU`.");
}

#[test]
fn rf02_oracle_is_accepted_without_the_config_item() {
    let evidences = "- `log.txt` (automática): `true`\n  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Trecho: a linha.\n  - Falha: erro.\n  - Cobre: RF-01\n  - Oráculo: humano\n";
    for lean in [true, false] {
        let project = planned(evidences);
        set_format(&project, "SPEC-001/TASK-01", lean);
        let config = project.harness().join("config/tasks.yml");
        let packaged = std::fs::read_to_string(&config).unwrap();
        assert_has(&packaged, CONFIG_ITEM);
        std::fs::write(&config, packaged.replace(CONFIG_ITEM, "")).unwrap();
        let text = expect(&project, &VALIDATE, 0);
        assert!(!text.contains("subitem desconhecido"), "{text}");
    }
}
