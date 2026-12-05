//! Testes de integração de `vostok decision log`: o registro das decisões tomadas sob o aval de
//! condução autônoma e as recusas (SPEC-082).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{failure_stderr, vostok_at, Project};
use vostok::commands::loops;

const ALL: &str = "C1,C2,C3,C4,C5,C6";
const HEADER: &str = "| # | Data | Etapa | Decisão | Checagens | Fonte |";

/// Projeto com a SPEC-001 em rascunho, já sob o aval até `approved`.
fn granted() -> Project {
    let project = Project::new();
    spec_and_grant(&project, "Conduzida");
    project
}

fn spec_and_grant(project: &Project, title: &str) {
    project
        .vostok()
        .args(["spec", "new", title])
        .assert()
        .success();
    grant(project, "SPEC-001");
}

fn grant(project: &Project, id: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", "approved", "--motivo", "conduz",
        ])
        .assert()
        .success();
}

/// Troca um texto de `config/autonomy.yml`, sempre antes do `grant` (o aval guarda o hash do arquivo).
fn set_config(project: &Project, from: &str, to: &str) {
    let file = project.harness().join("config/autonomy.yml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{from} não está em autonomy.yml");
    fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn decisions(project: &Project, id: &str) -> PathBuf {
    project
        .harness()
        .join("work/decisoes")
        .join(format!("{id}.md"))
}

fn log(project: &Project, id: &str, text: &str, checks: &str, etapa: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args([
        "decision", "log", id, text, "--checks", checks, "--etapa", etapa, "--fonte", "RF-02",
    ]);
    command
}

fn answer(project: &Project, id: &str, pergunta: &str, resposta: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args([
        "decision",
        "answer",
        id,
        "--pergunta",
        pergunta,
        "--resposta",
        resposta,
    ]);
    command
}

fn answer_replacing(
    project: &Project,
    id: &str,
    pergunta: &str,
    resposta: &str,
    number: &str,
) -> assert_cmd::Command {
    let mut command = answer(project, id, pergunta, resposta);
    command.args(["--substitui", number]);
    command
}

fn stdout_of(mut command: assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn voltas(project: &Project, id: &str) -> String {
    fs::read_to_string(
        project
            .harness()
            .join("work/voltas")
            .join(format!("{id}.md")),
    )
    .unwrap_or_default()
}

fn sig(text: &str) -> String {
    loops::signature(&[text])
}

fn set_loops(project: &Project, from: &str, to: &str) {
    let file = project.harness().join("config/loops.yml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{from} não está em loops.yml");
    fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn report(project: &Project, id: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args(["decision", "report", id]);
    command
}

fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

#[test]
fn decision_log_with_aval_and_all_checks_appends_a_row() {
    let project = granted();
    let output = log(
        &project,
        "SPEC-001",
        "Seguir o refinamento",
        ALL,
        "refine-spec",
    )
    .assert()
    .success()
    .get_output()
    .stdout
    .clone();
    assert!(String::from_utf8(output)
        .unwrap()
        .contains("Decisão 1 registrada"),);
    let text = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(text.contains(HEADER), "{text}");
    let row = text
        .lines()
        .find(|line| line.starts_with("| 1 |"))
        .unwrap_or_else(|| panic!("sem a linha 1: {text}"));
    assert!(
        row.contains("| refine-spec | Seguir o refinamento | C1,C2,C3,C4,C5,C6 | RF-02 |"),
        "{row}"
    );
}

#[test]
fn decision_log_twice_keeps_the_first_row_and_numbers_the_second() {
    let project = granted();
    log(&project, "SPEC-001", "Primeira", ALL, "refine-spec")
        .assert()
        .success();
    let first = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    log(&project, "SPEC-001", "Segunda", ALL, "refine-spec")
        .assert()
        .success();
    let second = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(second.starts_with(&first), "{second}");
    assert!(second.contains("| 2 |"), "{second}");
}

#[test]
fn decision_log_without_aval_is_refused_and_writes_nothing() {
    let project = Project::new();
    project
        .vostok()
        .args(["spec", "new", "Sem aval"])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("não está sob o aval"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_of_another_spec_cites_the_owner() {
    let project = granted();
    project
        .vostok()
        .args(["spec", "new", "Outra"])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-002", "X", ALL, "refine-spec"));
    assert!(
        stderr.contains("O aval ativo é da SPEC-001 e vale só para ela"),
        "{stderr}"
    );
    assert!(!decisions(&project, "SPEC-002").exists());
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_after_revoke_or_end_is_refused() {
    let project = granted();
    project
        .vostok()
        .args([
            "spec", "autonomy", "revoke", "SPEC-001", "--motivo", "parar",
        ])
        .assert()
        .success();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("foi revogado"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());

    let ended = granted();
    let file = ended
        .harness()
        .join("work/specs/draft/SPEC-001-conduzida.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen("status: draft", "status: approved", 1)).unwrap();
    let stderr = failure_stderr(&mut log(&ended, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("terminou"), "{stderr}");
    assert!(!decisions(&ended, "SPEC-001").exists());
}

#[test]
fn decision_log_with_a_missing_check_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5",
        "refine-spec",
    ));
    assert!(stderr.contains("faltam as checagens: C6"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_with_an_unknown_check_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5,C6,C9",
        "refine-spec",
    ));
    assert!(stderr.contains("checagem desconhecida: C9"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_follows_the_checks_of_the_config() {
    let project = Project::new();
    set_config(&project, "  C6:", "  C7: \"Outra.\"\n  C6:");
    spec_and_grant(&project, "Conduzida");
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "refine-spec"));
    assert!(stderr.contains("faltam as checagens: C7"), "{stderr}");
    log(
        &project,
        "SPEC-001",
        "X",
        "C1,C2,C3,C4,C5,C6,C7",
        "refine-spec",
    )
    .assert()
    .success();
}

#[test]
fn decision_log_with_empty_text_or_invalid_etapa_is_refused() {
    let project = granted();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "  ", ALL, "refine-spec"));
    assert!(
        stderr.contains("a decisão não pode ficar vazia"),
        "{stderr}"
    );
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "Refine Spec"));
    assert!(stderr.contains("etapa inválida"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_escapes_pipes_and_joins_lines() {
    let project = granted();
    project
        .vostok()
        .args([
            "decision",
            "log",
            "SPEC-001",
            "A | B\nC",
            "--checks",
            ALL,
            "--etapa",
            "refine-spec",
            "--fonte",
            "msg | x",
        ])
        .assert()
        .success();
    let text = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(text.contains("| A \\| B C |"), "{text}");
    assert!(text.contains("| msg \\| x |"), "{text}");
}

#[test]
fn decision_log_without_fonte_is_refused() {
    let project = granted();
    let stderr = failure_stderr(project.vostok().args([
        "decision",
        "log",
        "SPEC-001",
        "X",
        "--checks",
        ALL,
        "--etapa",
        "refine-spec",
    ]));
    assert!(stderr.contains("--fonte"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
    let stderr = failure_stderr(project.vostok().args([
        "decision",
        "log",
        "SPEC-001",
        "X",
        "--checks",
        ALL,
        "--etapa",
        "refine-spec",
        "--fonte",
        "  ",
    ]));
    assert!(stderr.contains("a fonte não pode ficar vazia"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_log_with_an_efeito_checks_external_effects() {
    let project = granted();
    let with_effect = |project: &Project, effect: &str| {
        let mut command = log(project, "SPEC-001", "Publicar", ALL, "refine-spec");
        command.args(["--efeito", effect]);
        command
    };
    let stderr = failure_stderr(&mut with_effect(&project, "push"));
    assert!(
        stderr.contains("o efeito externo push não está autorizado"),
        "{stderr}"
    );
    let stderr = failure_stderr(&mut with_effect(&project, "deploy"));
    assert!(stderr.contains("efeito desconhecido: deploy"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());

    let other = Project::new();
    set_config(&other, "push: false", "push: true");
    spec_and_grant(&other, "Conduzida");
    with_effect(&other, "push").assert().success();
    let text = fs::read_to_string(decisions(&other, "SPEC-001")).unwrap();
    assert!(text.contains("(efeito: push)"), "{text}");
}

#[test]
fn decision_log_checks_the_validation_of_the_etapa() {
    let project = granted();
    for etapa in ["approve-spec", "approve-plan", "approve-task"] {
        let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, etapa));
        assert!(
            stderr.contains(&format!("a validação da etapa {etapa} não passou (C6)")),
            "{stderr}"
        );
        assert!(!decisions(&project, "SPEC-001").exists());
    }
    log(&project, "SPEC-001", "X", ALL, "refine-spec")
        .assert()
        .success();
}

#[test]
fn decision_log_finish_task_checks_the_tasks() {
    let project = granted();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "finish-task"));
    assert!(
        stderr.contains("a validação da etapa finish-task não passou (C6)"),
        "{stderr}"
    );
    let state = project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01/estado.yml");
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "id: TASK-01\nstatus: blocked\n").unwrap();
    let stderr = failure_stderr(&mut log(&project, "SPEC-001", "X", ALL, "finish-task"));
    assert!(stderr.contains("TASK-01 bloqueada"), "{stderr}");
    assert!(!decisions(&project, "SPEC-001").exists());
    fs::write(
        &state,
        "id: TASK-01\nstatus: validating\ntests_result: passed\nregression_result: passed\nevidence_result: passed\n",
    )
    .unwrap();
    log(&project, "SPEC-001", "X", ALL, "finish-task")
        .assert()
        .success();
}

#[test]
fn decision_log_at_max_decisions_is_refused() {
    let project = Project::new();
    set_config(&project, "max_decisions: 0", "max_decisions: 1");
    spec_and_grant(&project, "Conduzida");
    log(&project, "SPEC-001", "Primeira", ALL, "refine-spec")
        .assert()
        .success();
    let first = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    let stderr = failure_stderr(&mut log(
        &project,
        "SPEC-001",
        "Segunda",
        ALL,
        "refine-spec",
    ));
    assert!(
        stderr.contains("atingiu o limite de 1 decisões"),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(decisions(&project, "SPEC-001")).unwrap(),
        first
    );
}

#[test]
fn decision_count_appears_in_the_status() {
    let project = granted();
    for text in ["Primeira", "Segunda"] {
        log(&project, "SPEC-001", text, ALL, "refine-spec")
            .assert()
            .success();
    }
    let output = project
        .vostok()
        .args(["spec", "autonomy", "status", "SPEC-001"])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Decisões registradas: 2"), "{text}");
}

#[test]
fn decision_group_is_in_the_help() {
    let project = Project::new();
    let output = vostok_at(project.root()).arg("--help").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("  decision "), "{text}");
}

fn spec_new(project: &Project, title: &str) {
    project
        .vostok()
        .args(["spec", "new", title])
        .assert()
        .success();
}

#[test]
fn decision_answer_without_aval_appends_a_row_without_loop() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Quatro"));
    assert!(
        out.contains("Resposta 1 registrada em work/decisoes/SPEC-001.md."),
        "{out}"
    );
    assert!(!out.contains("## Voltas detectadas"), "{out}");
    let file = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    assert!(file.contains("# Decisões autônomas: SPEC-001"), "{file}");
    assert!(file.contains(HEADER), "{file}");
    let tail = format!(
        "| resposta | Qual o teto? → Quatro | - | usuário, assinatura {} |",
        sig("Qual o teto?")
    );
    assert!(file.lines().any(|l| l.ends_with(&tail)), "{file}");
    assert_eq!(voltas(&project, "SPEC-001"), "");
}

#[test]
fn decision_answer_repeated_question_counts_a_loop_and_prints_the_current_answer() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "qual o  TETO", "Cinco"));
    let expected = [
        "Resposta 2 registrada em work/decisoes/SPEC-001.md.",
        "Já respondida na resposta 1: Qual o teto? → Quatro",
        "## Voltas detectadas",
        "- pergunta-repetida em SPEC-001: 2 de 1 (resposta vigente 1: Qual o teto? → Quatro)",
    ];
    let mut at = 0;
    for part in expected {
        let found = out[at..]
            .find(part)
            .unwrap_or_else(|| panic!("falta {part}: {out}"));
        at += found + part.len();
    }
    assert!(!out.contains("Freio:"), "{out}");
    let v = voltas(&project, "SPEC-001");
    assert!(
        v.contains(&format!(
            "| pergunta-repetida | SPEC-001 | {} | 2 | 1 | não |",
            sig("Qual o teto?")
        )),
        "{v}"
    );
}

#[test]
fn decision_answer_substitui_replaces_without_counting_a_loop() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    answer(&project, "SPEC-001", "qual o  TETO", "Cinco")
        .assert()
        .success();
    let out = stdout_of(answer_replacing(
        &project,
        "SPEC-001",
        "Qual o teto?",
        "Seis",
        "1",
    ));
    assert!(
        out.contains("Resposta 3 registrada em work/decisoes/SPEC-001.md (substitui a 1)."),
        "{out}"
    );
    assert!(!out.contains("Já respondida"), "{out}");
    assert!(!out.contains("## Voltas detectadas"), "{out}");
    let file = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    let line3 = file.lines().find(|l| l.starts_with("| 3 |")).unwrap();
    assert!(
        line3.ends_with(&format!(
            "| usuário, assinatura {}, substitui 1 |",
            sig("Qual o teto?")
        )),
        "{line3}"
    );
    let v = voltas(&project, "SPEC-001");
    assert!(v.contains("| 1 |"), "{v}");
    assert!(!v.lines().any(|l| l.starts_with("| 2 |")), "{v}");
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Sete"));
    assert!(
        out.contains("Já respondida na resposta 3: Qual o teto? → Seis"),
        "{out}"
    );
    assert!(
        out.contains(
            "- pergunta-repetida em SPEC-001: 3 de 1 (resposta vigente 3: Qual o teto? → Seis)"
        ),
        "{out}"
    );
}

#[test]
fn decision_answer_same_question_in_another_spec_counts_nothing() {
    let project = Project::new();
    spec_new(&project, "Uma");
    spec_new(&project, "Outra");
    let first = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Quatro"));
    let second = stdout_of(answer(&project, "SPEC-002", "Qual o teto?", "Quatro"));
    assert!(!first.contains("## Voltas detectadas"), "{first}");
    assert!(!second.contains("## Voltas detectadas"), "{second}");
    assert!(
        second.contains("Resposta 1 registrada em work/decisoes/SPEC-002.md."),
        "{second}"
    );
    assert_eq!(voltas(&project, "SPEC-001"), "");
    assert_eq!(voltas(&project, "SPEC-002"), "");
}

#[test]
fn decision_answer_substitui_of_a_missing_or_replaced_answer_is_refused() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let path = decisions(&project, "SPEC-001");
    let before = fs::read_to_string(&path).unwrap();
    let err = failure_stderr(&mut answer_replacing(
        &project,
        "SPEC-001",
        "Qual o teto?",
        "Cinco",
        "7",
    ));
    assert!(err.contains("a SPEC-001 não tem a resposta 7"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    answer_replacing(&project, "SPEC-001", "Qual o teto?", "Cinco", "1")
        .assert()
        .success();
    let before = fs::read_to_string(&path).unwrap();
    let err = failure_stderr(&mut answer_replacing(
        &project,
        "SPEC-001",
        "Qual o teto?",
        "Seis",
        "1",
    ));
    assert!(
        err.contains("a resposta 1 já foi substituída pela 2"),
        "{err}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn decision_answer_with_empty_text_or_unknown_spec_is_refused() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    let err = failure_stderr(&mut answer(&project, "SPEC-001", "  ", "Quatro"));
    assert!(err.contains("a pergunta não pode ficar vazia"), "{err}");
    let err = failure_stderr(&mut answer(&project, "SPEC-001", "Qual o teto?", " "));
    assert!(err.contains("a resposta não pode ficar vazia"), "{err}");
    let err = failure_stderr(&mut answer(&project, "SPEC-009", "Qual o teto?", "Quatro"));
    assert!(err.contains("spec SPEC-009 não encontrada"), "{err}");
    assert!(!decisions(&project, "SPEC-001").exists());
}

#[test]
fn decision_answer_escapes_pipes_and_shares_the_numbering_with_decision_log() {
    let project = granted();
    log(&project, "SPEC-001", "Primeira", ALL, "refine-spec")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "A | B?", "linha1\nlinha2"));
    assert!(out.contains("Resposta 2 registrada"), "{out}");
    let file = fs::read_to_string(decisions(&project, "SPEC-001")).unwrap();
    let tail = format!(
        "| resposta | A \\| B? → linha1 linha2 | - | usuário, assinatura {} |",
        sig("A | B?")
    );
    assert!(file.lines().any(|l| l.ends_with(&tail)), "{file}");
    let out = stdout_of(answer(&project, "SPEC-001", "A | B?", "outra"));
    assert!(
        out.contains("Já respondida na resposta 2: A | B? → linha1 linha2"),
        "{out}"
    );
    assert!(!out.contains("Freio:"), "{out}");
    let out = stdout_of(log(&project, "SPEC-001", "Segunda", ALL, "refine-spec"));
    assert!(out.contains("Decisão 4 registrada"), "{out}");
}

#[test]
fn decision_answer_with_zero_limit_prints_the_answer_without_loop() {
    let project = Project::new();
    set_loops(&project, "pergunta-repetida: 1", "pergunta-repetida: 0");
    spec_new(&project, "Refinada");
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Cinco"));
    assert!(out.contains("Já respondida na resposta 1"), "{out}");
    assert!(!out.contains("## Voltas detectadas"), "{out}");
    assert_eq!(voltas(&project, "SPEC-001"), "");
}

#[test]
fn decision_report_lists_only_the_loops_of_the_aval() {
    let project = granted();
    answer(&project, "SPEC-001", "Antes", "a")
        .assert()
        .success();
    answer(&project, "SPEC-001", "Antes", "b")
        .assert()
        .success();
    pause();
    project
        .vostok()
        .args(["spec", "autonomy", "revoke", "SPEC-001", "--motivo", "pare"])
        .assert()
        .success();
    pause();
    answer(&project, "SPEC-001", "Depois", "c")
        .assert()
        .success();
    answer(&project, "SPEC-001", "Depois", "d")
        .assert()
        .success();
    let v = voltas(&project, "SPEC-001");
    assert!(
        v.contains(&sig("Antes")) && v.contains(&sig("Depois")),
        "{v}"
    );
    let out = stdout_of(report(&project, "SPEC-001"));
    assert!(out.contains("# Relatório da condução: SPEC-001"), "{out}");
    assert!(out.contains("Revogado em"), "{out}");
    assert!(
        out.contains(&format!(
            "| 1 | resposta | Antes → a | usuário, assinatura {} |",
            sig("Antes")
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "| pergunta-repetida | SPEC-001 | {} | 2 | 1 | não |",
            sig("Antes")
        )),
        "{out}"
    );
    assert!(
        out.contains("Voltas no aval: 1 de 2 registradas na spec."),
        "{out}"
    );
    assert!(!out.contains("Depois → c"), "{out}");
    assert!(!out.contains(&sig("Depois")), "{out}");
}

#[test]
fn decision_report_with_active_aval_lists_decisions_and_loops() {
    let project = granted();
    log(
        &project,
        "SPEC-001",
        "Seguir o refinamento",
        ALL,
        "refine-spec",
    )
    .assert()
    .success();
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    answer(&project, "SPEC-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(report(&project, "SPEC-001"));
    for part in [
        "Aval: desde draft, até approved, dado em",
        "| # | Etapa | Decisão | Fonte |",
        "| 1 | refine-spec | Seguir o refinamento | RF-02 |",
        "| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |",
        "| pergunta-repetida | SPEC-001 |",
        "Voltas no aval: 1 de 1 registradas na spec.",
    ] {
        assert!(out.contains(part), "falta {part}: {out}");
    }
    assert!(!out.contains("Revogado em"), "{out}");
}

#[test]
fn decision_report_without_loops_or_decisions_says_none() {
    let project = granted();
    let out = stdout_of(report(&project, "SPEC-001"));
    assert!(out.contains("Nenhuma decisão registrada no aval."), "{out}");
    assert!(out.contains("Nenhuma volta registrada no aval."), "{out}");
    assert!(
        out.contains("Voltas no aval: 0 de 0 registradas na spec."),
        "{out}"
    );
}

#[test]
fn decision_report_without_aval_is_refused() {
    let project = Project::new();
    spec_new(&project, "Refinada");
    let err = failure_stderr(&mut report(&project, "SPEC-001"));
    assert!(
        err.contains("a SPEC-001 não teve aval de condução autônoma"),
        "{err}"
    );
    let err = failure_stderr(&mut report(&project, "SPEC-009"));
    assert!(err.contains("spec SPEC-009 não encontrada"), "{err}");
}

// --- Respostas do projeto (SPEC-098) ---

fn project_new(project: &Project, title: &str) {
    project
        .vostok()
        .args(["project", "new", title])
        .assert()
        .success();
}

fn child_of(project: &Project, title: &str, parent: &str) {
    let out = stdout_of({
        let mut command = project.vostok();
        command.args(["spec", "new", title]);
        command
    });
    let id = out
        .split_whitespace()
        .find(|word| word.starts_with("SPEC-"))
        .map(|word| word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
        .unwrap_or_else(|| panic!("sem ID na saída: {out}"))
        .to_string();
    let draft = project.harness().join("work/specs/draft");
    let file = fs::read_dir(&draft)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&id))
        })
        .unwrap_or_else(|| panic!("rascunho de {id} não encontrado"));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\nstatus: draft\n"), "{text}");
    fs::write(
        &file,
        text.replacen(
            "\nstatus: draft\n",
            &format!("\nstatus: draft\nparent: {parent}\n"),
            1,
        ),
    )
    .unwrap();
}

fn in_order(out: &str, expected: &[&str]) {
    let mut at = 0;
    for part in expected {
        let found = out[at..]
            .find(part)
            .unwrap_or_else(|| panic!("falta {part}: {out}"));
        at += found + part.len();
    }
}

#[test]
fn project_answer_is_recorded_in_the_project_file() {
    let project = Project::new();
    project_new(&project, "Loja");
    let out = stdout_of(answer(&project, "PRJ-001", "Qual o teto?", "Quatro"));
    assert!(
        out.contains("Resposta 1 registrada em work/decisoes/PRJ-001.md."),
        "{out}"
    );
    let text = fs::read_to_string(decisions(&project, "PRJ-001")).unwrap();
    assert!(
        text.contains(&format!(
            "| resposta | Qual o teto? → Quatro | - | usuário, assinatura {} |",
            sig("Qual o teto?")
        )),
        "{text}"
    );
    assert!(voltas(&project, "PRJ-001").is_empty());
}

#[test]
fn project_answer_repeated_in_the_project_counts_a_loop() {
    let project = Project::new();
    project_new(&project, "Loja");
    answer(&project, "PRJ-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "PRJ-001", "qual o  TETO", "Cinco"));
    assert!(
        out.contains("Já respondida na resposta 1: Qual o teto? → Quatro"),
        "{out}"
    );
    assert!(
        out.contains("- pergunta-repetida em PRJ-001: 2 de 1"),
        "{out}"
    );
    let v = voltas(&project, "PRJ-001");
    assert!(
        v.contains(&format!(
            "| pergunta-repetida | PRJ-001 | {} | 2 | 1 | não |",
            sig("Qual o teto?")
        )),
        "{v}"
    );
}

#[test]
fn project_answer_repeated_in_a_child_spec_warns_and_counts() {
    let project = Project::new();
    project_new(&project, "Loja");
    child_of(&project, "Filha", "PRJ-001");
    answer(&project, "PRJ-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "qual o  TETO", "Cinco"));
    in_order(
        &out,
        &[
            "Resposta 1 registrada em work/decisoes/SPEC-001.md.",
            "Já respondida no PRJ-001, resposta 1: Qual o teto? → Quatro",
            "## Voltas detectadas",
            "- pergunta-repetida em SPEC-001: 2 de 1 (resposta vigente do PRJ-001, 1: Qual o teto? → Quatro)",
        ],
    );
    let v = voltas(&project, "PRJ-001");
    assert!(
        v.contains(&format!(
            "| pergunta-repetida | SPEC-001 | {} | 2 | 1 | não |",
            sig("Qual o teto?")
        )),
        "{v}"
    );
    assert!(voltas(&project, "SPEC-001").is_empty());
    let status = stdout_of({
        let mut command = project.vostok();
        command.args(["loops", "status", "PRJ-001"]);
        command
    });
    assert!(
        status.contains("| pergunta-repetida | SPEC-001 | 1 | 2 | 1 | não |"),
        "{status}"
    );
}

#[test]
fn project_answer_follows_the_replacement_in_the_project() {
    let project = Project::new();
    project_new(&project, "Loja");
    child_of(&project, "Filha", "PRJ-001");
    answer(&project, "PRJ-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    answer_replacing(&project, "PRJ-001", "Qual o teto?", "Seis", "1")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Sete"));
    assert!(
        out.contains("Já respondida no PRJ-001, resposta 2: Qual o teto? → Seis"),
        "{out}"
    );
}

#[test]
fn project_answer_in_a_spec_without_parent_counts_nothing() {
    let project = Project::new();
    project_new(&project, "Loja");
    spec_new(&project, "Solta");
    answer(&project, "PRJ-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Cinco"));
    assert!(!out.contains("Já respondida"), "{out}");
    assert!(!out.contains("## Voltas detectadas"), "{out}");
    assert!(voltas(&project, "PRJ-001").is_empty());
}

#[test]
fn project_answer_own_answer_of_the_child_wins() {
    let project = Project::new();
    project_new(&project, "Loja");
    child_of(&project, "Filha", "PRJ-001");
    answer(&project, "SPEC-001", "Qual o teto?", "Três")
        .assert()
        .success();
    answer(&project, "PRJ-001", "Qual o teto?", "Quatro")
        .assert()
        .success();
    let out = stdout_of(answer(&project, "SPEC-001", "Qual o teto?", "Cinco"));
    assert!(
        out.contains("Já respondida na resposta 1: Qual o teto? → Três"),
        "{out}"
    );
    assert!(!out.contains("Já respondida no PRJ-001"), "{out}");
    let v = voltas(&project, "SPEC-001");
    assert!(v.contains("| pergunta-repetida | SPEC-001 |"), "{v}");
}

#[test]
fn project_answer_of_a_missing_project_is_refused() {
    let project = Project::new();
    let err = failure_stderr(&mut answer(&project, "PRJ-009", "Qual o teto?", "Quatro"));
    assert!(err.contains("projeto PRJ-009 não encontrado"), "{err}");
    let err = failure_stderr(&mut answer(&project, "PRX-001", "Qual o teto?", "Quatro"));
    assert!(err.contains("spec PRX-001 não encontrada"), "{err}");
    assert!(!decisions(&project, "PRJ-009").exists());
}
