//! Achados da revisão do código na recusa do oráculo: tentativas, `task advance`, evidência aceita e
//! acompanhante do print (SPEC-110, TASK-03).

mod common;

use common::advancing::{scene, Scene, BASE, TASK_DIR, TESTS_PROOF};
use common::closing::{self, checked_ahead, state, PASSING};
use common::detail_fixture::{task_file, write_file};
use common::task_format::set_format;
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const SOURCE: &str = "saida.txt";
const SCREEN: &str = "tela.txt";
const EXPLAINED: &str = "  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n";
const DELIVERY: &str = "## O que foi executado\n\nUm.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nLeia.\n";
const EVIDENCE_RUN: [&str; 4] = ["task", "evidence", SPEC, TASK];

fn log_evidence(trecho: &str) -> String {
    format!("- `log.txt` (automática): `cat {SOURCE}`\n{EXPLAINED}  - Trecho: `{trecho}`\n")
}

fn print_evidence() -> String {
    format!("- `tela.png` (print): `printf 'PNG1' > \"$VOSTOK_EVIDENCE/tela.png\"; cp {SCREEN} \"$VOSTOK_EVIDENCE/tela.estrutura.yml\"`\n{EXPLAINED}  - Trecho: `Spec cancelada`\n")
}

/// Tira da saída impressa os textos que o baseline da tarefa leria como falha.
fn masked(text: &str) -> String {
    text.replace("FAILED", "<falha>")
        .replace("Error", "<erro>")
        .replace("error", "<erro>")
}

fn show(args: &[&str], code: i32, text: &str) {
    println!(
        "\n$ vostok {}\n{}código: {code}",
        args.join(" "),
        masked(text)
    );
}

fn vostok(project: &Project, args: &[&str]) -> (i32, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    show(args, code, &text);
    (code, text)
}

#[track_caller]
fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let (actual, text) = vostok(project, args);
    assert_eq!(actual, code, "{args:?}\n{text}");
    text
}

fn ahead(project: &Project) -> (i32, String) {
    let output = checked_ahead(project, SPEC, TASK).output().unwrap();
    let code = output.status.code().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    show(
        &["task", "evidence", SPEC, TASK, "--antecipada"],
        code,
        &text,
    );
    (code, text)
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

fn write_verification(project: &Project, evidences: &str) {
    write_file(
        project,
        &format!("{FOLDER}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
}

fn output_is(project: &Project, text: &str) {
    write_file(project, SOURCE, &format!("{text}\n"));
}

fn screen_is(project: &Project, text: &str) {
    write_file(project, SCREEN, &format!("texto: |\n  {text}\n"));
}

/// Tarefa do formato novo, marcada e em execução.
fn marked(evidences: &str) -> Project {
    let project = closing::project("[manual]");
    closing::add(&project, TASK, PASSING);
    closing::add(&project, "TASK-02", PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    let running = state(&project, TASK).replace("status: pending", "status: in_progress");
    write_file(
        &project,
        &format!("{FOLDER}/estado.yml"),
        &format!("{running}oracle: 1\n"),
    );
    write_file(&project, &format!("{FOLDER}/entrega.md"), DELIVERY);
    write_verification(&project, evidences);
    project
}

#[test]
fn resume_counts_the_same_output_again() {
    let project = marked(&log_evidence("soma pronta"));
    output_is(&project, "primeira saída");
    expect(&project, &EVIDENCE_RUN, 1);
    output_is(&project, "segunda saída");
    expect(&project, &EVIDENCE_RUN, 1);
    assert_has(&state(&project, TASK), "status: blocked");
    expect(
        &project,
        &["task", "resume", SPEC, TASK, "tente de novo"],
        0,
    );
    assert_has(&state(&project, TASK), "attempts: 0");
    expect(&project, &EVIDENCE_RUN, 1);
    assert_has(&state(&project, TASK), "attempts: 1");
}

#[test]
fn advance_shows_the_refused_evidence() {
    let project = scene(&Scene {
        echo: "nada",
        proofs: &[TESTS_PROOF],
        ..BASE
    });
    let marked = format!("{}oracle: 1\n", task_file(&project, TASK, "estado.yml"));
    write_file(&project, &format!("{TASK_DIR}/estado.yml"), &marked);
    let (code, text) = vostok(&project, &["task", "advance", SPEC, TASK]);
    assert_ne!(code, 0, "{}", masked(&text));
    assert_has(
        &text,
        "Parar: evidências: EV-01 saida.txt: o Trecho não apareceu: `ok`.",
    );
    assert_has(&text, "Próximo: vostok task check SPEC-001 TASK-01;");
}

#[test]
fn accepted_evidence_refused_by_the_oracle_is_generated_again() {
    let project = marked(&log_evidence("soma pronta"));
    output_is(&project, "soma pronta");
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{}", masked(&text));
    expect(
        &project,
        &["task", "evidence", SPEC, TASK, "--reviewed", "EV-01"],
        0,
    );
    output_is(&project, "soma conferida");
    write_verification(&project, &log_evidence("soma conferida"));
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{}", masked(&text));
    let log = task_file(&project, TASK, "evidencias/log.txt");
    assert_has(&log, "soma conferida");
}

#[test]
fn companion_counts_as_content() {
    let project = marked(&print_evidence());
    screen_is(&project, "Algo deu errado");
    expect(&project, &EVIDENCE_RUN, 1);
    expect(&project, &EVIDENCE_RUN, 1);
    assert_has(&state(&project, TASK), "attempts: 1");
    screen_is(&project, "Outra tela errada");
    expect(&project, &EVIDENCE_RUN, 1);
    assert_has(&state(&project, TASK), "attempts: 2");
}
