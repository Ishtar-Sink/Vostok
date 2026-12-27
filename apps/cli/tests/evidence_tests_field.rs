//! Evidência decidida pelos testes citados em `Testes`: validação, geração e conferência (SPEC-130, TASK-06).

mod common;

use common::closing::{self, checked_ahead, state, PASSING};
use common::detail_fixture::{self, fill_task, two_roots_project, write_file};
use common::finalize_light::{full_project, passes, write_spec, write_task};
use common::task_format::set_format;
use common::Project;
use vostok::commands::task_flow::content_is_lean;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FIRST: &str = "SPEC-001/TASK-01";
const ALL_KINDS: &str = "[automática, \"automática, da verificação\", diff, manual, print]";
const AUTOMATIC: &str = "- `saida.txt` (automática): `cat saida-dos-testes.txt`\n";
const FROM_VERIFY: &str = "- `saida.txt` (automática, da verificação)\n";
const OUTPUT_FILE: &str = "saida-dos-testes.txt";
const EXPLAINED: &str = "  - Título: A soma passa\n  - Mostra: a soma dá o valor certo.\n";
const INDEX: &str = "vostok/work/evidence-index/index.yml";
const VALIDATE_PLAN: [&str; 4] = ["plan", "approve", "validate", SPEC];
const VALIDATE_TASK: [&str; 5] = ["task", "adjust", "validate", SPEC, TASK];
const OLD_FIELDS: [&str; 3] = ["Título", "Prova", "Falha"];

/// Linhas do teste `soma` passado, falho, pulado e ausente, em cada ferramenta.
const TOOLS: [[&str; 4]; 3] = [
    [
        "test calc::soma ... ok",
        "test calc::soma ... FAILED",
        "test calc::soma ... ignored",
        "test calc::outro ... ok",
    ],
    [
        " ✓ src/calc.test.ts > soma 3ms",
        " × src/calc.test.ts > soma 3ms",
        " ↓ src/calc.test.ts > soma",
        " ✓ src/calc.test.ts > outro 3ms",
    ],
    [
        "tests/test_calc.py::soma PASSED   [100%]",
        "tests/test_calc.py::soma FAILED   [100%]",
        "tests/test_calc.py::soma SKIPPED (rede) [100%]",
        "tests/test_calc.py::outro PASSED  [100%]",
    ],
];

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run(project: &Project, args: &[&str]) -> (bool, String) {
    let (ok, stdout, stderr) = detail_fixture::run(project, args);
    println!(
        "\n$ vostok {}\n{stdout}{stderr}passou: {ok}",
        args.join(" ")
    );
    (ok, format!("{stdout}{stderr}"))
}

fn with_tests(names: &str) -> String {
    format!("{AUTOMATIC}{EXPLAINED}  - Testes: {names}\n  - Cobre: RF-01\n")
}

fn write_verification(project: &Project, verify: &str, evidences: &str) {
    println!("\nevidências:\n{evidences}");
    write_file(
        project,
        &format!("vostok/work/tasks/{FIRST}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{verify}\n\n### Evidências\n\n{evidences}"),
    );
}

/// Duas tarefas detalhadas, a primeira no formato pedido e com as evidências dadas.
fn planned(lean: bool, evidences: &str) -> Project {
    let project = two_roots_project();
    fill_task(&project, TASK, "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, FIRST, lean);
    write_verification(&project, PASSING, evidences);
    project
}

fn started(verify: &str, evidences: &str, output: &str) -> Project {
    let project = closing::project(ALL_KINDS);
    closing::add(&project, TASK, PASSING);
    set_format(&project, FIRST, true);
    write_file(&project, OUTPUT_FILE, &format!("{output}\n"));
    write_verification(&project, verify, evidences);
    closing::start(&project, TASK);
    project
}

/// Tarefa do formato novo em execução; `output` é o que o comando da evidência imprime.
fn running(evidences: &str, output: &str) -> Project {
    started(PASSING, evidences, output)
}

fn ahead(project: &Project) -> (bool, String) {
    let output = checked_ahead(project, SPEC, TASK).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!(
        "\n$ vostok task evidence {SPEC} {TASK} --antecipada\n{text}código: {:?}",
        output.status.code()
    );
    (output.status.success(), text)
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

fn missing_field(field: &str) -> String {
    format!("sem o subitem '{field}'")
}

/// A geração recusa, cita o problema da `saida.txt` e deixa a tarefa em execução.
#[track_caller]
fn refuses(project: &Project, problem: &str) -> String {
    let (ok, text) = ahead(project);
    assert!(!ok, "{text}");
    assert_has(&text, &format!("- saida.txt: {problem}"));
    assert_has(&state(project, TASK), "status: in_progress");
    text
}

#[track_caller]
fn approves(project: &Project) -> String {
    let (ok, text) = ahead(project);
    assert!(ok, "{text}");
    text
}

#[test]
fn evidence_with_tests_needs_title_explanation_and_cobre() {
    let project = planned(true, &with_tests("`calc::soma`, `calc > divide`"));
    for args in [&VALIDATE_PLAN[..], &VALIDATE_TASK[..]] {
        let (ok, text) = run(&project, args);
        assert!(ok, "{text}");
    }
    let project = planned(true, &format!("{AUTOMATIC}  - Testes: `soma`\n"));
    let (ok, text) = run(&project, &VALIDATE_PLAN);
    assert!(!ok);
    for field in ["Título", "Prova", "Cobre"] {
        assert_has(&text, &missing_field(field));
    }
    for field in ["Trecho", "Falha", "Onde olhar"] {
        assert_lacks(&text, &missing_field(field));
    }
}

#[test]
fn automatic_evidence_without_tests_needs_trecho_too() {
    let verify = "```bash\n# evidência: saida.txt\ntrue\n```";
    let complete = format!("{EXPLAINED}  - Trecho: `a`\n  - Cobre: RF-01\n");
    let without = |line: &str| complete.replace(line, "");
    let cases = [
        (complete.clone(), None),
        (complete.replace("Mostra", "Prova"), None),
        (without("  - Trecho: `a`\n"), Some("Trecho")),
        (without("  - Título: A soma passa\n"), Some("Título")),
        (
            without("  - Mostra: a soma dá o valor certo.\n"),
            Some("Prova"),
        ),
        (without("  - Cobre: RF-01\n"), Some("Cobre")),
    ];
    for head in [AUTOMATIC, FROM_VERIFY] {
        for (fields, missing) in &cases {
            let evidences = format!("{head}{fields}");
            let project = planned(true, &evidences);
            if head == FROM_VERIFY {
                write_verification(&project, verify, &evidences);
            }
            let (ok, text) = run(&project, &VALIDATE_PLAN);
            assert_eq!(ok, missing.is_none(), "{text}");
            if let Some(field) = missing {
                assert_has(&text, &missing_field(field));
            }
            assert_lacks(&text, &missing_field("Falha"));
        }
    }
}

#[test]
fn print_keeps_the_fields_of_today() {
    for head in [
        "- `tela.png` (print): `true`\n",
        "- `novo.diff` (diff): `novo.txt`\n",
    ] {
        let project = planned(true, &format!("{head}  - Cobre: RF-01\n"));
        let (ok, text) = run(&project, &VALIDATE_PLAN);
        assert!(!ok);
        for field in OLD_FIELDS.iter().chain(&["Trecho"]) {
            assert_has(&text, &missing_field(field));
        }
    }
}

#[test]
fn tests_field_out_of_place_is_refused() {
    let format_problem = "fora do formato (use os nomes entre crases, separados por vírgula)";
    let print = "- `tela.png` (print): `true`\n";
    let cases = [
        (AUTOMATIC, "  - Testes: soma\n", format_problem),
        (AUTOMATIC, "  - Testes: `soma`, divide\n", format_problem),
        (
            AUTOMATIC,
            "  - Testes: `soma`\n  - Testes: `divide`\n",
            "repetido na mesma evidência",
        ),
        (
            print,
            "  - Testes: `soma`\n",
            "em evidência que não é automática",
        ),
    ];
    for (head, fields, problem) in cases {
        let project = planned(true, &format!("{head}{fields}  - Cobre: RF-01\n"));
        for args in [&VALIDATE_PLAN[..], &VALIDATE_TASK[..]] {
            let (ok, text) = run(&project, args);
            assert!(!ok);
            let expected = format!("'Evidências' com 'Testes' {problem}: {}", head.trim_end());
            assert_has(&text, &expected);
        }
    }
}

#[test]
fn old_format_keeps_its_refusals() {
    let project = planned(false, &with_tests("`soma`"));
    let (ok, text) = run(&project, &VALIDATE_PLAN);
    assert!(!ok);
    let unknown = text
        .lines()
        .find(|line| line.contains("com subitem desconhecido 'Testes'"))
        .unwrap_or_else(|| panic!("sem a recusa do subitem em:\n{text}"));
    let (_, known) = unknown.split_once("(use: ").unwrap();
    assert_has(known, "Trecho");
    assert_lacks(known, "Testes");

    let project = planned(
        false,
        &format!("{AUTOMATIC}  - Trecho: `a`\n  - Cobre: RF-01\n"),
    );
    let (ok, text) = run(&project, &VALIDATE_PLAN);
    assert!(!ok);
    for field in OLD_FIELDS {
        assert_has(&text, &missing_field(field));
    }
}

#[test]
fn content_format_is_read_from_the_front_matter() {
    let cases = [
        ("---\nid: TASK-01\nflow: 2\n---\n\n# Tarefa\n", true),
        ("---\nid: TASK-01\n---\n\n# Tarefa\n", false),
        ("# Tarefa\n", false),
        ("---\nid: TASK-01\n---\n\nflow: 2\n", false),
    ];
    for (content, expected) in cases {
        assert_eq!(content_is_lean(content).unwrap(), expected, "{content}");
    }
    let error = content_is_lean("---\nflow: dois\n---\n").unwrap_err();
    assert_has(&error.to_string(), "'dois'");
}

#[test]
fn passed_tests_approve_without_the_user() {
    for [passed, ..] in TOOLS {
        let project = running(&with_tests("`soma`"), passed);
        let text = approves(&project);
        assert_lacks(&text, "a conferir (mostre");
        assert_has(&state(&project, TASK), "status: executed");
        let (ok, text) = run(&project, &["task", "reviews", SPEC]);
        assert!(ok);
        assert_lacks(&text, "EV-01");
    }
    let by_snippet = format!("{AUTOMATIC}  - Trecho: `soma`\n  - Cobre: RF-01\n");
    let project = running(&by_snippet, TOOLS[0][0]);
    approves(&project);
    assert_has(&state(&project, TASK), "status: awaiting_review");
}

#[test]
fn failed_skipped_and_absent_tests_are_refused() {
    for [_, failed, skipped, absent] in TOOLS {
        for (output, problem) in [
            (failed, "o teste `soma` falhou"),
            (skipped, "o teste `soma` foi pulado"),
            (absent, "o teste `soma` não aparece na saída"),
        ] {
            refuses(&running(&with_tests("`soma`"), output), problem);
        }
    }
}

#[test]
fn partial_name_is_refused() {
    let project = running(&with_tests("`soma`"), "test calc::soma_dois ... ok");
    refuses(&project, "o teste `soma` não aparece na saída");
}

#[test]
fn zero_tests_with_code_0_is_refused() {
    let output = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed";
    let text = refuses(
        &running(&with_tests("`soma`"), output),
        "o teste `soma` não aparece na saída",
    );
    assert_has(&text, "nenhum teste reconhecido; confira test_pass_marks");
}

#[test]
fn one_bad_test_refuses_the_evidence() {
    let output = "test soma ... ok\ntest lenta ... ignored";
    let text = refuses(
        &running(&with_tests("`soma`, `lenta`"), output),
        "o teste `lenta` foi pulado",
    );
    assert_lacks(&text, "o teste `soma`");
}

#[test]
fn command_with_error_is_still_refused() {
    let evidences = with_tests("`soma`").replace("testes.txt`", "testes.txt; exit 3`");
    let project = running(&evidences, "test soma ... ok");
    let (ok, text) = ahead(&project);
    assert!(!ok);
    assert_has(
        &text,
        "`cat saida-dos-testes.txt; exit 3` terminou com erro",
    );
}

#[test]
fn verification_evidence_checks_the_tests() {
    let verify = format!("```bash\n# evidência: saida.txt\ncat {OUTPUT_FILE}\n```");
    let evidences = format!("{FROM_VERIFY}  - Testes: `soma`\n  - Cobre: RF-01\n");
    approves(&started(&verify, &evidences, "test soma ... ok"));
    refuses(
        &started(&verify, &evidences, "test soma ... ignored"),
        "o teste `soma` foi pulado",
    );
}

#[test]
fn accepting_by_hand_does_not_skip_the_tests() {
    let project = running(&with_tests("`soma`"), "test soma ... ignored");
    refuses(&project, "o teste `soma` foi pulado");
    let accept = ["task", "evidence", SPEC, TASK, "--reviewed", "EV-01"];
    let (ok, text) = run(&project, &accept);
    assert!(ok, "{text}");
    refuses(&project, "o teste `soma` foi pulado");
}

#[test]
fn refused_evidence_is_not_reused() {
    let index = |output: &str| {
        let project = running(&with_tests("`soma`"), output);
        ahead(&project);
        let index = std::fs::read_to_string(project.root().join(INDEX)).unwrap_or_default();
        println!("índice:\n{index}");
        index
    };
    assert_has(&index("test soma ... ok"), TASK);
    assert_lacks(&index("test soma ... ignored"), TASK);
}

#[test]
fn finalization_counts_only_what_awaits_the_user() {
    let project = full_project();
    write_spec(&project);
    write_task(&project, FIRST, TASK, "done", "RF-01, RF-02");
    let by_snippet = "- `outra.txt` (automática): `true`\n  - Trecho: `a`\n  - Cobre: RF-02\n";
    write_verification(
        &project,
        PASSING,
        &format!("{}{by_snippet}", with_tests("`soma`")),
    );
    let text = passes(&project, &["finalize", "sources", SPEC]);
    assert_has(&text, "1 a conferir, 1 sem conferência exigida");
}
