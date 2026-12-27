//! Revisão do código no lugar da do roteiro: risco, roteiro do revisor e decisões (SPEC-130, TASK-07).

mod common;

use common::advancing::{self, SPEC_FILE, SPEC_TEXT, TASK_DIR};
use common::code_review::*;
use common::detail_fixture::{set_status, write_file};
use common::task_format::set_format;
use common::Project;

const REVIEW_FILE: &str = "vostok/work/tasks/SPEC-001/TASK-01/revisoes/revisor.md";
const SKIPPED_REVIEW: &str = "Dispensadas da revisão do roteiro (sem risco): ";
const SKIPPED_REHEARSAL: &str = "Dispensadas do ensaio (sem risco): ";
const OUTPUT_LIMIT: usize = 28_000;

/// TASK-01 e TASK-02 pendentes, no formato novo; só as de `risky` têm risco alto.
fn planned(risky: &[&str]) -> Project {
    let project = advancing::project_for("[]");
    write_file(&project, SPEC_FILE, SPEC_TEXT);
    for id in ["TASK-01", "TASK-02"] {
        write_file(&project, &advancing::change_file(id), "um\n");
        let risk = if risky.contains(&id) { "sim" } else { "não" };
        let state = format!(
            "{}profile: padrao\nhigh_risk: {risk}\n",
            advancing::state_of(id, "pending")
        );
        advancing::write_task_folder(&project, id, &state, &advancing::BASE);
        set_format(&project, &format!("SPEC-001/{id}"), true);
    }
    project
}

fn brief_task(project: &Project, ids: &[&str]) -> String {
    let args = [&["review", "brief", "task", "SPEC-001"], ids].concat();
    let (code, stdout, stderr) = shown(project, &args, None);
    assert_eq!(code, 0, "{stderr}");
    stdout
}

fn rehearse(project: &Project, ids: &[&str]) -> Output {
    shown(
        project,
        &[&["task", "rehearse", "SPEC-001"], ids].concat(),
        None,
    )
}

fn rehearsed(project: &Project, id: &str) -> bool {
    project
        .root()
        .join(advancing::task_dir(id))
        .join("ensaio")
        .exists()
}

fn review_file(project: &Project) -> String {
    std::fs::read_to_string(project.root().join(REVIEW_FILE)).unwrap_or_default()
}

fn recorded(project: &Project, rows: &[(&str, &str)], round: &str) {
    let (code, _, stderr) = record(project, &findings(rows), &["--rodada", round]);
    assert_eq!(code, 0, "{stderr}");
}

#[test]
fn risk_only_the_task_of_risk_is_reviewed() {
    let project = planned(&["TASK-01"]);
    let stdout = brief_task(&project, &[]);
    assert!(
        stdout.starts_with(&format!("{SKIPPED_REVIEW}TASK-02.\n")),
        "{stdout}"
    );
    let (reviewed, context) = stdout.split_once("\n## Contexto\n\n").expect("## Contexto");
    for part in [
        "execucao.md",
        "verificacao.md",
        "criterios.md",
        "tecnico.md",
    ] {
        assert_has(reviewed, &format!("`{TASK_DIR}/{part}`"));
    }
    assert_lacks(reviewed, "SPEC-001/TASK-02/");
    assert_has(context, "SPEC-001/TASK-02/");
}

#[test]
fn risk_all_dispensed_prints_only_the_line() {
    let project = planned(&[]);
    let all = brief_task(&project, &[]);
    assert_eq!(all, format!("{SKIPPED_REVIEW}TASK-01, TASK-02.\n"));
    let one = brief_task(&project, &["TASK-02"]);
    assert_eq!(one, format!("{SKIPPED_REVIEW}TASK-02.\n"));
}

#[test]
fn risk_format_1_is_still_reviewed() {
    let project = planned(&[]);
    set_format(&project, "SPEC-001/TASK-01", false);
    let folder = project.root().join(advancing::task_dir("TASK-02"));
    set_format(&project, "SPEC-001/TASK-02", false);
    std::fs::remove_file(folder.join("estado.yml")).unwrap();
    let stdout = brief_task(&project, &["TASK-01", "TASK-02"]);
    assert_has(&stdout, "SPEC-001/TASK-01/tecnico.md");
    assert_has(&stdout, "SPEC-001/TASK-02/tecnico.md");
    assert_lacks(&stdout, "Dispensadas");
}

#[test]
fn rehearsal_runs_only_the_task_of_risk() {
    let project = planned(&["TASK-01"]);
    let (code, stdout, _) = rehearse(&project, &[]);
    assert_eq!(code, 0);
    assert_has(&stdout, &format!("{SKIPPED_REHEARSAL}TASK-02.\n"));
    assert!(rehearsed(&project, "TASK-01"));
    assert!(!rehearsed(&project, "TASK-02"));
}

#[test]
fn rehearsal_all_dispensed_runs_nothing() {
    let project = planned(&[]);
    let (code, stdout, _) = rehearse(&project, &["TASK-01"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, format!("{SKIPPED_REHEARSAL}TASK-01.\n"));
    assert!(!rehearsed(&project, "TASK-01"));
}

#[test]
fn rehearsal_started_task_is_refused_before_the_dispensation() {
    let project = planned(&[]);
    set_status(&project, "TASK-01", "in_progress");
    let (code, stdout, stderr) = rehearse(&project, &["TASK-01"]);
    assert_ne!(code, 0);
    assert_has(&stderr, "já foi iniciada");
    assert_lacks(&stdout, "Dispensadas");
}

#[test]
fn code_brief_brings_criteria_cases_and_decisions() {
    let project = executed(true);
    let (code, stdout, _) = brief(&project, &[]);
    assert_eq!(code, 0);
    for expected in [
        "# Critérios\n\n",
        "- [ ] Critério (RF-01).",
        "# Requisitos e casos de teste\n\n| RF-01 | O arquivo ganha a segunda linha. |\n| CT-01 | Ler o arquivo mostra as duas linhas. |\n",
        "# Decisões\n\n",
        "| Um arquivo | Basta |",
        "4. Confira se cada critério, requisito e caso de teste tem código e teste",
        HEADER,
        "+dois",
    ] {
        assert_has(&stdout, expected);
    }
    assert_lacks(&stdout, "RF-02");
}

/// Tarefa avulsa do formato novo em execução, com `a.txt` mudado depois do commit.
fn quick_task() -> Project {
    let project = executed(false);
    let from = project.root().join(TASK_DIR);
    let to = project.root().join("vostok/work/tasks/QT-001");
    std::fs::rename(from, &to).unwrap();
    write_file(&project, "a.txt", "um\n");
    let head = git_base(&project);
    let state = format!("id: QT-001\nstatus: in_progress\ndepends_on: []\nflow: 2\nbaseline_commit: {head}\nbaseline_dirty: []\n");
    std::fs::write(to.join("estado.yml"), state).unwrap();
    write_file(&project, "a.txt", "um\ndois\n");
    project
}

#[test]
fn code_brief_of_the_quick_task_has_no_spec_rows() {
    let project = quick_task();
    let args = [
        "review",
        "brief",
        "diff",
        "QT-001",
        "QT-001",
        "--persona",
        "revisor",
    ];
    let (code, stdout, stderr) = shown(&project, &args, None);
    assert_eq!(code, 0, "{stderr}");
    assert_has(&stdout, "# Critérios\n\n");
    assert_has(&stdout, "# Decisões\n\n");
    assert_lacks(&stdout, "# Requisitos e casos de teste");
}

#[test]
fn code_brief_lists_the_files_of_a_big_diff() {
    let project = executed(true);
    let lines = OUTPUT_LIMIT / 20;
    write_file(&project, "a.txt", &"conteudo-alterado-a\n".repeat(lines));
    write_file(&project, "b.txt", &"conteudo-criado-b\n".repeat(lines));
    let (code, stdout, _) = brief(&project, &[]);
    assert_eq!(code, 0);
    assert_has(
        &stdout,
        "A diff não cabe numa leitura. Leia todos os arquivos",
    );
    assert_has(&stdout, "um por um, com git diff ");
    assert_has(&stdout, &format!("(alterado, +{lines} -1)"));
    assert_has(&stdout, "- `a.txt` (");
    assert_has(&stdout, "- `b.txt` (");
    assert_has(&stdout, &format!("+{lines} -0)"));
    assert_lacks(&stdout, "conteudo-alterado-a");
    assert_lacks(&stdout, "conteudo-criado-b");
}

#[test]
fn code_brief_has_one_more_round() {
    let project = executed(true);
    assert_has(&brief(&project, &[]).1, "- Rodada: 1 de 2");
    let third = brief(&project, &["--rodada", "3"]).1;
    assert_has(&third, "Limite de 2 rodada(s)");
    let other = [
        "review",
        "brief",
        "diff",
        "SPEC-001",
        TASK,
        "--persona",
        "qa-lead",
    ];
    assert_has(&shown(&project, &other, None).1, "- Rodada: 1 de 1");
}

#[test]
fn record_requires_the_scope_of_each_finding() {
    let project = executed(true);
    let old = "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | a.txt:1 | Falta | Pôr |\n";
    let (code, _, stderr) = record(&project, old, &[]);
    assert_ne!(code, 0);
    assert_has(&stderr, "não tem a coluna \"Muda o escopo\"; use: ");
    assert_has(&stderr, HEADER);
    let (code, _, stderr) = record(&project, &findings(&[("bloqueia", "talvez")]), &[]);
    assert_ne!(code, 0);
    assert_has(
        &stderr,
        "'talvez' na linha 1 não é sim nem não em \"Muda o escopo\"",
    );
    assert_eq!(review_file(&project), "");
}

#[test]
fn record_keeps_the_scope_in_the_seventh_column() {
    let project = executed(true);
    recorded(&project, &[("bloqueia", "não"), ("recomenda", "sim")], "1");
    let title = "| # | Severidade | Onde | Problema | Sugestão | Decisão | Muda o escopo |";
    let first = "| 1 | bloqueia | a.txt:1 | Problema 1 | Sugestão 1 |";
    let before = review_file(&project);
    assert_has(&before, title);
    let row = before.lines().find(|line| line.starts_with(first));
    assert!(
        row.is_some_and(|line| line.ends_with(" | não |")),
        "{before}"
    );
    assert_eq!(decide(&project, "1", "corrigir", None).0, 0);
    let after = review_file(&project);
    assert_has(&after, title);
    let decided = format!("{first} corrigir: decisão do agente, sem mudar o escopo | não |");
    assert_has(&after, &decided);
    assert_has(&after, " | sim |\n");
}

#[test]
fn decide_agent_fixes_without_the_user_words() {
    let project = executed(true);
    recorded(&project, &[("bloqueia", "não")], "1");
    let (code, _, stderr) = decide(&project, "1", "corrigir", None);
    assert_eq!(code, 0, "{stderr}");
    assert_has(
        &review_file(&project),
        "corrigir: decisão do agente, sem mudar o escopo",
    );
}

#[track_caller]
fn assert_needs_the_user(project: &Project, number: &str, decision: &str, motive: &str) {
    let before = review_file(project);
    let (code, _, stderr) = decide(project, number, decision, None);
    assert_ne!(code, 0);
    assert_has(&stderr, &format!("o achado {number} precisa do usuário ({motive}); mostre-o e use --motivo \"<palavras do usuário>\""));
    assert_eq!(review_file(project), before);
}

#[test]
fn decide_needs_the_user_words() {
    let project = executed(true);
    recorded(&project, &[("bloqueia", "sim"), ("bloqueia", "não")], "1");
    assert_needs_the_user(&project, "1", "corrigir", "muda o escopo");
    assert_needs_the_user(&project, "2", "aceitar", "só corrigir dispensa a pergunta");
    assert_eq!(decide(&project, "1", "aceitar", Some("pode seguir")).0, 0);
    assert_has(&review_file(&project), "aceitar: pode seguir");
    assert_eq!(decide(&project, "2", "corrigir", None).0, 0);
    write_file(&project, "a.txt", "um\ndois\ntres\n");
    recorded(&project, &[("bloqueia", "não")], "2");
    assert_needs_the_user(&project, "1", "corrigir", "última rodada");
}

#[test]
fn decide_of_others_keeps_the_refusal() {
    let old = "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | a.txt:1 | Falta | Pôr |\n";
    let refusal = "informe o motivo com --motivo";
    let project = executed(true);
    let of_other = |action: &'static str, extra: &[&'static str]| -> Vec<&'static str> {
        let base = [
            "review",
            action,
            "diff",
            "SPEC-001",
            TASK,
            "--persona",
            "qa-lead",
        ];
        [&base, extra].concat()
    };
    assert_eq!(shown(&project, &of_other("record", &[]), Some(old)).0, 0);
    let (code, _, stderr) = shown(&project, &of_other("decide", &["1", "corrigir"]), None);
    assert_ne!(code, 0);
    assert_has(&stderr, refusal);
    set_format(&project, FOLDER, false);
    assert_eq!(record(&project, old, &[]).0, 0);
    let (code, _, stderr) = decide(&project, "1", "corrigir", None);
    assert_ne!(code, 0);
    assert_has(&stderr, refusal);
}

#[test]
fn personas_lists_the_reviewer_once() {
    let project = executed(true);
    write_file(
        &project,
        "vostok/config/reviews.yml",
        "diff_reviewers:\n  revisor:\n    quando: [\"*.txt\"]\n    momento: before_done\n",
    );
    let args = ["review", "personas", "SPEC-001", TASK];
    let rows = |stdout: &str| -> Vec<String> {
        stdout
            .lines()
            .filter(|line| line.starts_with("| revisor "))
            .map(str::to_string)
            .collect()
    };
    let lean = shown(&project, &args, None).1;
    assert_eq!(
        rows(&lean),
        ["| revisor | review.code | after_check | sim | `a.txt` |"]
    );
    set_format(&project, FOLDER, false);
    let legacy = shown(&project, &args, None).1;
    assert_eq!(
        rows(&legacy),
        ["| revisor | diff_reviewers | before_done | não | `a.txt` |"]
    );
}
