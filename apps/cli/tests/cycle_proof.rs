//! Linha `Prova:` dos critérios: validação nos dois validadores e marcação dos critérios cuja prova
//! vale (SPEC-111, RF-15, RF-17, CB-07, CT-15).

mod common;

use common::detail_fixture::{
    fill_task, run, set_config, task_file, two_roots_project, write_file,
};
use common::Project;
use vostok::commands::cycle::proof::{mark_proven, Marking, PendingCriterion};
use vostok::harness::Harness;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const SPEC_TEXT: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
const VERIFY: &str = "```bash\n# evidência: testes.txt\necho passou\n```";
const EVIDENCES: &str = "- `saida.txt` (automática): `echo ok`\n  - Título: Saída do eco\n  - Prova: o eco responde.\n  - Trecho: a linha `ok`.\n  - Falha: se aparecer `erro`, o eco quebrou.\n- `testes.txt` (automática, da verificação)\n  - Título: Saída dos testes\n  - Prova: os testes passam.\n  - Trecho: a linha `passou`.\n  - Falha: se aparecer `erro`, os testes quebraram.";
const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
const PROOFS: [&str; 4] = [
    "verificação:testes.txt",
    "EV-01",
    "verificação:testes.txt, EV-02",
    "",
];
const NO_PROOF: &str = "sem prova ligada";
const UNTESTED: &str = "os testes da tarefa ainda não passaram";

/// Critérios da cena: um por prova, com "Como comprovar" e, se houver, a linha `Prova:`.
fn criteria(proofs: &[&str]) -> String {
    let items: Vec<String> = proofs
        .iter()
        .map(|proof| {
            let line = if proof.is_empty() {
                String::new()
            } else {
                format!("\n  > Prova: {proof}")
            };
            format!("- [ ] Critério (RF-01).\n\n  > Como comprovar: ver.{line}")
        })
        .collect();
    format!("### Concluída quando\n\n{}\n", items.join("\n\n"))
}

fn verification(verify: &str) -> String {
    format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{verify}\n\n### Evidências\n\n{EVIDENCES}\n")
}

fn ok(project: &Project, args: &[&str]) -> String {
    let (success, stdout, stderr) = run(project, args);
    assert!(success, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

fn task_step(project: &Project, step: &str) {
    ok(project, &["task", step, "SPEC-001", "TASK-01"]);
}

/// Tarefa em pasta, em execução, com o baseline coletado.
fn running_task(proofs: &[&str]) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", "[automática]");
    write_file(&project, "a.txt", "um\n");
    write_file(&project, SPEC_FILE, SPEC_TEXT);
    let parts = [
        ("estado.yml", "id: TASK-01\nspec: SPEC-001\nstatus: in_progress\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n".to_string()),
        ("execucao.md", "### Mudar\n\n- `a.txt` (alterar): muda.\n".to_string()),
        ("verificacao.md", verification(VERIFY)),
        ("criterios.md", criteria(proofs)),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ];
    for (name, text) in parts {
        write_file(&project, &format!("{TASK_DIR}/{name}"), &text);
    }
    task_step(&project, "baseline");
    project
}

/// A tarefa de `running_task` com os testes, a regressão e as evidências passados.
fn verified_task(proofs: &[&str]) -> Project {
    let project = running_task(proofs);
    for step in ["tests", "regression", "evidence"] {
        task_step(&project, step);
    }
    project
}

/// Duas tarefas detalhadas, a TASK-01 com a Verificação, as evidências e os critérios da cena.
fn detailed_tasks(proofs: &[&str]) -> Project {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    write_file(
        &project,
        &format!("{TASK_DIR}/verificacao.md"),
        &verification(VERIFY),
    );
    write_file(
        &project,
        &format!("{TASK_DIR}/criterios.md"),
        &criteria(proofs),
    );
    project
}

fn marking(project: &Project) -> Marking {
    let harness = Harness {
        root: project.harness(),
    };
    mark_proven(&harness, "SPEC-001", "TASK-01").unwrap()
}

fn pending(number: usize, linked: bool, reason: &str) -> PendingCriterion {
    PendingCriterion {
        number,
        linked,
        reason: reason.to_string(),
    }
}

fn reasons(marking: &Marking) -> Vec<String> {
    marking
        .pending
        .iter()
        .map(|item| item.reason.clone())
        .collect()
}

fn review(project: &Project, flag: &str, extra: &[&str]) {
    let mut args = vec!["task", "evidence", "SPEC-001", "TASK-01", flag, "saida.txt"];
    args.extend_from_slice(extra);
    ok(project, &args);
}

#[test]
fn criteria_with_valid_proofs_are_marked_once() {
    let project = verified_task(&PROOFS);
    review(&project, "--reviewed", &[]);
    let first = marking(&project);
    assert_eq!(first.marked, vec![1, 2, 3]);
    assert_eq!(first.pending, vec![pending(4, false, NO_PROOF)]);
    let marks = task_file(&project, "TASK-01", "criterios.md");
    assert_eq!(marks.matches("- [x] ").count(), 3, "{marks}");
    assert_eq!(marks.matches("- [ ] ").count(), 1, "{marks}");
    let record = task_file(&project, "TASK-01", "registro.md");
    assert!(
        record.contains("| critérios | marcados | 1, 2, 3 |"),
        "{record}"
    );
    let second = marking(&project);
    assert_eq!(second.marked, Vec::<usize>::new());
    assert_eq!(second.pending, first.pending);
    assert_eq!(task_file(&project, "TASK-01", "registro.md"), record);
}

#[test]
fn evidence_waiting_for_the_user_or_rejected_keeps_the_criterion_open() {
    let project = verified_task(&["EV-01"]);
    let waiting = marking(&project);
    assert_eq!(
        waiting.pending,
        vec![pending(1, true, "EV-01 espera a conferência do usuário")]
    );
    review(&project, "--rejected", &["--motivo", "falta o total"]);
    let rejected = marking(&project);
    assert_eq!(rejected.marked, Vec::<usize>::new());
    assert_eq!(
        rejected.pending,
        vec![pending(1, true, "EV-01 foi recusada: falta o total")]
    );
    let marks = task_file(&project, "TASK-01", "criterios.md");
    assert!(!marks.contains("- [x] "), "{marks}");
}

#[test]
fn every_cited_proof_needs_to_hold() {
    let project = running_task(&PROOFS);
    task_step(&project, "tests");
    let result = marking(&project);
    assert_eq!(result.marked, vec![1]);
    assert_eq!(
        reasons(&result),
        [
            "EV-01 ainda não foi gerada",
            "EV-02: a etapa de evidências ainda não passou",
            NO_PROOF,
        ]
    );
}

#[test]
fn proofs_of_untested_code_do_not_count() {
    let project = running_task(&PROOFS[..2]);
    assert_eq!(reasons(&marking(&project)), [UNTESTED, UNTESTED]);
    task_step(&project, "tests");
    write_file(&project, "a.txt", "dois\n");
    let code = "o código de \"Mudar\" mudou depois dos testes";
    assert_eq!(reasons(&marking(&project)), [code, code]);
    write_file(&project, "a.txt", "um\n");
    let verification_file = format!("{TASK_DIR}/verificacao.md");
    write_file(
        &project,
        &verification_file,
        &verification(&VERIFY.replace("echo passou", "echo passou bem")),
    );
    let checks = "a Verificação ou o Baseline mudou depois dos testes";
    let result = marking(&project);
    assert_eq!(reasons(&result), [checks, checks]);
    assert_eq!(result.marked, Vec::<usize>::new());
}

#[test]
fn task_without_proofs_is_marked_by_the_agent_and_finishes() {
    let project = verified_task(&["", ""]);
    let result = marking(&project);
    assert_eq!(result.marked, Vec::<usize>::new());
    assert_eq!(
        result.pending,
        vec![pending(1, false, NO_PROOF), pending(2, false, NO_PROOF)]
    );
    review(&project, "--reviewed", &[]);
    ok(
        &project,
        &["task", "mark-criteria", "SPEC-001", "TASK-01", "1", "2"],
    );
    task_step(&project, "finish");
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(state.contains("status: done"), "{state}");
}

/// Linhas de erro de prova dos dois validadores.
fn proof_errors(project: &Project) -> [Vec<String>; 2] {
    let commands: [&[&str]; 2] = [
        &["plan", "approve", "validate", "SPEC-001"],
        &["task", "adjust", "validate", "SPEC-001", "TASK-01"],
    ];
    commands.map(|args| {
        let (success, stdout, stderr) = run(project, args);
        assert!(!success, "{args:?} passou:\n{stdout}");
        stderr
            .lines()
            .filter(|line| line.contains("com prova"))
            .map(str::to_string)
            .collect()
    })
}

#[test]
fn validation_refuses_a_proof_without_a_valid_target() {
    let format =
        |item: &str| format!("prova fora do formato ({item}; use verificação:<rótulo> ou EV-NN)");
    let cases = [
        (
            "verificação:outro.txt",
            "prova que aponta para um rótulo inexistente na verificação (verificação:outro.txt)"
                .to_string(),
        ),
        (
            "EV-01, EV-03",
            "prova que aponta para uma evidência inexistente (EV-03)".to_string(),
        ),
        ("testes.txt", format("testes.txt")),
        ("EV-1", format("EV-1")),
        ("EV-01,", format("")),
        (" ", format("")),
    ];
    for (proof, error) in cases {
        let project = detailed_tasks(&[proof]);
        let ending = format!("'Concluída quando' com {error}: - [ ] Critério (RF-01).");
        for lines in proof_errors(&project) {
            assert_eq!(lines.len(), 1, "{proof:?}: {lines:?}");
            assert!(lines[0].ends_with(&ending), "{proof:?}: {lines:?}");
        }
    }
}

#[test]
fn validation_accepts_valid_proofs_and_criteria_without_them() {
    for proofs in [&PROOFS[..], &[""]] {
        let project = detailed_tasks(proofs);
        ok(&project, &["plan", "approve", "validate", "SPEC-001"]);
        ok(
            &project,
            &["task", "adjust", "validate", "SPEC-001", "TASK-01"],
        );
    }
}
