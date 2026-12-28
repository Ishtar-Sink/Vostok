//! Recusa da evidência reprovada na geração e na finalização, veredicto gravado e aviso na tarefa já
//! planejada (SPEC-110, TASK-03).

mod common;

use std::collections::BTreeMap;
use std::process::Command;

use common::closing::{self, checked_ahead, record, state, PASSING};
use common::detail_fixture::write_file;
use common::task_format::set_format;
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const ORACLES: &str = "vostok/work/tasks/SPEC-001/TASK-01/evidencias/oraculos";
const SOURCE: &str = "saida.txt";
const EVIDENCE: &str = "- `log.txt` (automática): `cat saida.txt`\n";
const EXPLAINED: &str = "  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n";
const GOOD: &str = "soma pronta";
const DELIVERY: &str = "## O que foi executado\n\nUm.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nLeia.\n";
const EVIDENCE_RUN: [&str; 4] = ["task", "evidence", SPEC, TASK];
const FINISH: [&str; 4] = ["task", "finish", SPEC, TASK];
const CHECK_JSON: [&str; 6] = ["task", "oracle", "check", SPEC, TASK, "--json"];
const VERDICT_FIELDS: [&str; 11] = [
    "evidencia",
    "arquivo",
    "oraculo",
    "resultado",
    "motivo",
    "conteudo",
    "acompanhante",
    "definicao",
    "itens",
    "cli",
    "data",
];

fn trecho(text: &str) -> String {
    format!("{EVIDENCE}{EXPLAINED}  - Trecho: `{text}`\n")
}

fn with_tests() -> String {
    format!("{EVIDENCE}{EXPLAINED}  - Testes: `soma`\n")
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

#[track_caller]
fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{text}"
    );
}

fn output_is(project: &Project, text: &str) {
    write_file(project, SOURCE, &format!("{text}\n"));
}

fn write_verification(project: &Project, evidences: &str) {
    write_file(
        project,
        &format!("{FOLDER}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
}

/// Tarefa do formato novo em execução, sem aprovação, para a definição poder mudar no meio.
fn task_with(evidences: &str, output: &str, marked: bool) -> Project {
    let project = closing::project("[manual]");
    closing::add(&project, TASK, PASSING);
    closing::add(&project, "TASK-02", PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    let mark = if marked { "oracle: 1\n" } else { "" };
    let running = state(&project, TASK).replace("status: pending", "status: in_progress");
    write_file(
        &project,
        &format!("{FOLDER}/estado.yml"),
        &format!("{running}{mark}"),
    );
    write_file(&project, &format!("{FOLDER}/entrega.md"), DELIVERY);
    write_verification(&project, evidences);
    output_is(&project, output);
    project
}

fn marked(evidences: &str, output: &str) -> Project {
    task_with(evidences, output, true)
}

fn verdict(project: &Project) -> serde_json::Value {
    let path = project.root().join(ORACLES).join("EV-01.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("sem {path:?}"));
    serde_json::from_str(&text).unwrap()
}

fn folder_bytes(project: &Project) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(project.root().join(ORACLES))
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).unwrap())
        })
        .collect()
}

/// Só as tarefas que chegam ao `finish` precisam dele, e ele só sai com a tarefa em execução.
fn collect_baseline(project: &Project) {
    expect(project, &["task", "baseline", SPEC, TASK], 0);
}

/// Passos da finalização até o `finish`, que fica para o teste.
fn validate(project: &Project) -> String {
    expect(project, &["task", "tests", SPEC, TASK], 0);
    expect(project, &["task", "regression", SPEC, TASK], 0);
    let text = expect(project, &EVIDENCE_RUN, 0);
    expect(project, &["task", "mark-criteria", SPEC, TASK, "1"], 0);
    text
}

#[test]
fn ct03_missing_trecho_refuses_ahead_and_keeps_the_task_running() {
    let project = marked(&trecho(GOOD), "outra coisa");
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{text}");
    assert_has(
        &text,
        "evidências antecipadas de TASK-01 reprovadas pelo oráculo",
    );
    assert_has(
        &text,
        "- EV-01 log.txt: o Trecho não apareceu: `soma pronta`.",
    );
    let state = state(&project, TASK);
    assert_has(&state, "status: in_progress");
    assert_has(&state, "attempts: 0");
    assert_has(&state, "evidence_result: null");
    assert_has(
        &record(&project, TASK),
        "| evidências antecipadas | reprovadas | EV-01 |",
    );
}

#[test]
fn ct04_failure_text_refuses_with_the_line() {
    let evidences = format!("{}  - Falha: se aparecer `FAILED`.\n", trecho(GOOD));
    let project = marked(&evidences, &format!("{GOOD}\ntest x ... FAILED"));
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{}", masked(&text));
    let line = verdict(&project)["itens"][1]["linha"].as_u64().unwrap();
    assert_has(
        &text,
        &format!("- EV-01 log.txt: a Falha apareceu na linha {line}: `FAILED`."),
    );
}

#[test]
fn ct09_same_content_counts_one_attempt() {
    let project = marked(&trecho(GOOD), "outra coisa");
    for _ in 0..2 {
        let text = expect(&project, &EVIDENCE_RUN, 1);
        assert_has(&text, "evidências de TASK-01 reprovadas pelo oráculo");
    }
    let state = state(&project, TASK);
    assert_has(&state, "attempts: 1");
    assert_has(&state, "evidence_result: failed");
    assert_has(&state, "status: in_progress");
    assert_has(&record(&project, TASK), "| evidências | failed |");
    let text = expect(&project, &FINISH, 1);
    assert_has(
        &text,
        "EV-01 log.txt: o Trecho não apareceu: `soma pronta`.",
    );
}

#[test]
fn rf09_new_content_counts_again_and_blocks_at_the_limit() {
    let project = marked(&trecho(GOOD), "primeira saída");
    expect(&project, &EVIDENCE_RUN, 1);
    output_is(&project, "segunda saída");
    let text = expect(&project, &EVIDENCE_RUN, 1);
    assert_has(&text, "template `blocker`");
    assert_has(&text, "- EV-01 log.txt:");
    let state = state(&project, TASK);
    assert_has(&state, "attempts: 2");
    assert_has(&state, "status: blocked");
}

#[test]
fn rf09_finish_reevaluates_a_changed_trecho() {
    let project = marked(&trecho(GOOD), GOOD);
    collect_baseline(&project);
    validate(&project);
    write_verification(&project, &trecho("soma conferida"));
    let text = expect(&project, &FINISH, 1);
    assert_has(
        &text,
        "EV-01 log.txt: o Trecho não apareceu: `soma conferida`.",
    );
}

#[test]
fn rf09_refused_ahead_returns_executed_task_to_running() {
    let project = marked(&trecho(GOOD), GOOD);
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{text}");
    assert_has(&state(&project, TASK), "status: executed");
    output_is(&project, "outra coisa");
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{text}");
    assert_has(&state(&project, TASK), "status: in_progress");
}

#[test]
fn rf09_refused_output_is_not_reused() {
    let evidences = format!("{}  - Depende: `valor.txt`\n", trecho(GOOD));
    let project = marked(&evidences, "outra coisa");
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{text}");
    output_is(&project, GOOD);
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn rf09_failed_cited_test_goes_through_the_gate() {
    let project = marked(&with_tests(), "test soma ... ok");
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{text}");
    assert_has(&state(&project, TASK), "status: executed");
    output_is(&project, "test soma ... FAILED");
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{}", masked(&text));
    assert_has(&text, "- EV-01 log.txt: o teste `soma` falhou.");
    assert_eq!(verdict(&project)["resultado"], "reprovou");
    assert_has(&state(&project, TASK), "status: in_progress");
    expect(&project, &EVIDENCE_RUN, 1);
    let state = state(&project, TASK);
    assert_has(&state, "attempts: 1");
    assert_has(&state, "evidence_result: failed");
}

#[test]
fn ct10_verdict_file_has_every_field() {
    for (output, result) in [(GOOD, "passou"), ("outra coisa", "reprovou")] {
        let project = marked(&trecho(GOOD), output);
        write_file(&project, &format!("{ORACLES}/EV-09.json"), "{}");
        write_file(&project, &format!("{ORACLES}/nota.txt"), "fica");
        ahead(&project);
        let verdict = verdict(&project);
        let fields = verdict.as_object().unwrap();
        for field in VERDICT_FIELDS {
            assert!(fields.contains_key(field), "sem {field}: {verdict}");
        }
        assert_eq!(fields.len(), VERDICT_FIELDS.len(), "{verdict}");
        assert_eq!(verdict["resultado"], result);
        assert_eq!(verdict["evidencia"], "EV-01");
        assert!(
            verdict["data"].as_str().unwrap().ends_with('Z'),
            "{verdict}"
        );
        let names: Vec<String> = folder_bytes(&project).into_keys().collect();
        assert_eq!(names, ["EV-01.json", "nota.txt"]);
    }
}

#[test]
fn ct10_check_is_repeatable_and_the_old_verdict_does_not_count() {
    let project = marked(&trecho(GOOD), GOOD);
    ahead(&project);
    let stored = folder_bytes(&project);
    let first = expect(&project, &CHECK_JSON, 0);
    assert_eq!(first, expect(&project, &CHECK_JSON, 0));
    assert_eq!(folder_bytes(&project), stored);
    write_verification(&project, &trecho("soma conferida"));
    let changed = expect(&project, &CHECK_JSON, 3);
    let start = changed.find('{').unwrap();
    let end = changed.rfind('}').unwrap();
    let report: serde_json::Value = serde_json::from_str(&changed[start..=end]).unwrap();
    assert_ne!(
        report["evidencias"][0]["definicao"],
        verdict(&project)["definicao"]
    );
}

#[test]
fn ct24_old_task_only_warns_and_reaches_done() {
    let evidences = format!("{EVIDENCE}{EXPLAINED}  - Trecho: `soma pronta`, `feita`\n");
    let project = task_with(&evidences, "outra coisa", false);
    collect_baseline(&project);
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{text}");
    // a busca antiga já cita a EV-01, e o aviso novo não repete
    assert_has(&text, "Trecho e Falha de EV-01 log.txt:");
    assert_lacks(&text, "Aviso: EV-01");
    let text = validate(&project);
    assert_has(
        &text,
        "Aviso: EV-01 log.txt: o Trecho não apareceu: `soma pronta`.",
    );
    let text = expect(&project, &FINISH, 0);
    assert_has(&text, "Tarefa TASK-01 concluída");
    assert_has(&state(&project, TASK), "attempts: 0");
    assert!(!project.root().join(ORACLES).exists());
}

fn git(project: &Project, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn rf26_old_diff_warns_about_text_only_in_removed_lines() {
    let evidences =
        format!("- `novo.diff` (diff): `alvo.txt`\n{EXPLAINED}  - Trecho: `linha antiga`\n");
    let project = task_with(&evidences, GOOD, false);
    write_file(&project, "alvo.txt", "linha antiga\n");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "alvo.txt"]);
    git(&project, &["commit", "-qm", "base"]);
    write_file(&project, "alvo.txt", "linha nova\n");
    let (code, text) = ahead(&project);
    assert_eq!(code, 0, "{text}");
    assert_has(
        &text,
        "Aviso: EV-01 novo.diff: o Trecho não apareceu: `linha antiga`.",
    );
}

#[test]
fn rf26_old_task_tests_refusal_stays() {
    let project = task_with(&with_tests(), "test soma ... FAILED", false);
    let (code, text) = ahead(&project);
    assert_eq!(code, 1, "{}", masked(&text));
    assert_has(&text, "evidências antecipadas de TASK-01 com erro");
    assert_has(&text, "- log.txt: o teste `soma` falhou");
    assert_has(&state(&project, TASK), "status: in_progress");
    assert!(!project.root().join(ORACLES).exists());
}
