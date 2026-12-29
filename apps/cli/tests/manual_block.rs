//! Bloqueio do caso de teste manual que não pôde ser testado (SPEC-135, RF-09, CT-09, CB-10).

mod common;

use common::cancel_fixture::set_state;
use common::detail_fixture::{task_file, write_file};
use common::manual_fixture::*;
use common::Project;

const REASON: &str = "sem o aparelho";
const BLOCK: [&str; 4] = ["--blocked", "EV-02", "--motivo", REASON];
const REJECT: [&str; 4] = ["--rejected", "EV-02", "--motivo", REASON];
const ACCEPT: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"];

fn generated(kinds: &str, evidences: &[&str]) -> Project {
    let p = running(kinds, evidences);
    ahead(&p);
    p
}

fn script() -> Project {
    generated("[manual]", &[SCRIPT])
}

fn with_marks<'a>(command: [&'a str; 4], marks: &'a str) -> Vec<&'a str> {
    [command.as_slice(), &["--marcas", marks]].concat()
}

/// Estado de cada linha da EV-02 no histórico, da mais antiga para a mais nova.
fn states(p: &Project) -> Vec<String> {
    task_file(p, TASK, "conferencias.md")
        .lines()
        .filter(|line| line.starts_with("| EV-02 |"))
        .filter_map(|line| line.split('|').nth(3))
        .map(|cell| cell.trim().to_string())
        .collect()
}

#[test]
fn ct09_block_without_reason_is_refused() {
    let p = script();
    for args in [
        ["--blocked", "EV-02"].as_slice(),
        &["--blocked", "EV-02", "--motivo", "  "],
    ] {
        not_decided(&p, args, "motivo do bloqueio");
    }
}

#[test]
fn ct09_blocked_case_waits_for_the_user() {
    let p = script();
    let stdout = decide(&p, &BLOCK);
    has(&stdout, "EV-02 protecao.png bloqueada: sem o aparelho. A TASK-01 espera o usuário; não há o que corrigir no código.");
    assert_eq!(status(&p), "awaiting_review");
    lacks(&field(&p, "rejected_evidences"), "protecao.png");
    let text = reviews(&p);
    has(&text, "EV-02 (bloqueada: sem o aparelho)");
    has(
        &text,
        "| - | TASK-01 | aguardar | bloqueada: EV-02 (sem o aparelho) |",
    );
    lacks(&text, "| corrigir |");
    lacks(&text, "| finalizar |");
    let text = shown(&p, &[]);
    has(&text, "Resultado: bloqueado: sem o aparelho");
    has(&text, "1 bloqueado");
}

#[test]
fn ct09_block_with_marks_names_the_items() {
    let p = script();
    not_decided(&p, &with_marks(BLOCK, "1:ok"), "bloqueado");
    decide(&p, &with_marks(BLOCK, "1:bloqueado"));
    has(
        &row(&p, "EV-02"),
        "| Item 1 bloqueado: sem o aparelho | 1:bloqueado |",
    );
    let p = script();
    decide(&p, &with_marks(BLOCK, "1:bloqueado,B1:bloqueado"));
    has(
        &row(&p, "EV-02"),
        "| Itens 1, B1 bloqueados: sem o aparelho | 1:bloqueado B1:bloqueado |",
    );
}

const ONLY_MANUAL: &str = "só a evidência manual de uma tarefa em pasta pode ficar bloqueada";

#[test]
fn ct09_block_is_only_for_an_open_manual_case() {
    single_file_task_is_refused();
    let p = script();
    let automatic = ["--blocked", "EV-01", "--motivo", REASON];
    not_decided(&p, &automatic, ONLY_MANUAL);
    for other in [
        ["--reviewed", "EV-02"].as_slice(),
        &["--rejected", "EV-02"],
        &["--undo", "EV-02"],
        &["--antecipada"],
        &["--origem", "autonoma"],
    ] {
        let args = [BLOCK.as_slice(), other].concat();
        not_decided(&p, &args, "cannot be used with");
    }
    set_state(&p, TASK, "status", "done");
    let (ok, stdout, stderr) = evidence(&p, &BLOCK);
    assert!(!ok, "{stdout}");
    has(&stderr, "TASK-01");
    lacks(&stderr, "unexpected argument");
    assert!(states(&p).is_empty(), "{:?}", states(&p));
}

#[track_caller]
fn single_file_task_is_refused() {
    let p = common::closing::project("[manual]");
    write_file(&p, "vostok/work/tasks/SPEC-001/TASK-01.md", "---\nid: TASK-01\nspec: SPEC-001\ntitle: \"Tarefa\"\nstatus: in_progress\n---\n\n# TASK-01: Tarefa\n\n## Execução\n\n### Mudar\n\n- `novo.txt` (criar): motivo\n\n### Evidências\n\n- `tela.png` (manual): foto da tela\n  - Prova: a tela abre.\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n");
    let args = ["--blocked", "EV-01", "--motivo", REASON];
    not_decided(&p, &args, ONLY_MANUAL);
}

#[test]
fn ct09_block_over_an_accepted_case_withdraws_it_first() {
    let p = script();
    decide(&p, &ACCEPT);
    ahead(&p);
    assert_eq!(status(&p), "executed");
    assert_eq!(field(&p, "evidence_result"), "passed");
    decide(&p, &BLOCK);
    assert_eq!(states(&p), ["conferida", "retirada", "bloqueada"]);
    assert_eq!(status(&p), "awaiting_review");
    assert_eq!(field(&p, "evidence_result"), "pending");
}

#[test]
fn ct09_blocked_case_can_be_decided_directly() {
    let p = script();
    decide(&p, &BLOCK);
    decide(&p, &ACCEPT);
    assert_eq!(states(&p), ["bloqueada", "conferida"]);
    let p = script();
    decide(&p, &BLOCK);
    decide(&p, &with_marks(REJECT, "1:falhou"));
    assert_eq!(states(&p), ["bloqueada", "recusada"]);
    has(&field(&p, "rejected_evidences"), "protecao.png");
    decide(&p, &BLOCK);
    assert_eq!(states(&p), ["bloqueada", "recusada", "bloqueada"]);
    lacks(&field(&p, "rejected_evidences"), "protecao.png");
    assert_eq!(status(&p), "in_progress");
}

#[test]
fn ct09_undo_removes_the_block() {
    let p = script();
    decide(&p, &BLOCK);
    let stdout = decide(&p, &["--undo", "EV-02", "--motivo", "engano"]);
    assert!(
        stdout.starts_with("Bloqueio de EV-02 protecao.png retirado: engano"),
        "{stdout}"
    );
    has(&reviews(&p), "EV-02 (falta testar)");
    assert!(!case(&p, "protecao.png").folder().join("rodadas").exists());
}

#[test]
fn ct09_blocked_case_takes_no_attachment() {
    let p = script();
    decide(&p, &BLOCK);
    let path = file(&p, "foto.png", b"foto");
    let args = ["EV-02", "--attach", path.to_str().unwrap()];
    refused(&p, &args, 1, "--undo");
}

#[test]
fn ct09_blocked_row_keeps_the_file_format() {
    let shape = |p: &Project| {
        let text = task_file(p, TASK, "conferencias.md");
        let header = text.lines().next().unwrap_or_default().to_string();
        let columns: Vec<usize> = text.lines().map(|line| line.matches('|').count()).collect();
        (header, columns)
    };
    let p = generated("[manual]", &[SCRIPT, PLAIN]);
    decide(&p, &["--reviewed", "EV-03", "--marcas", "1:ok"]);
    let (header, columns) = shape(&p);
    decide(&p, &BLOCK);
    let (after, blocked) = shape(&p);
    assert_eq!(after, header);
    assert_eq!(blocked.len(), columns.len() + 1);
    assert!(
        blocked.iter().all(|count| *count == columns[0]),
        "{blocked:?}"
    );
    has(&row(&p, "EV-02"), "| protecao.png | bloqueada |");
    reviews(&p);
}

#[test]
fn cb10_block_with_a_failure_is_refused() {
    let p = script();
    let args = with_marks(BLOCK, "1:falhou,B1:bloqueado");
    not_decided(&p, &args, "use --rejected");
}

#[test]
fn cb10_rejection_with_a_failure_keeps_the_block_in_the_text() {
    let p = script();
    decide(&p, &with_marks(REJECT, "1:falhou,B1:bloqueado"));
    has(
        &row(&p, "EV-02"),
        "| Item 1 falhou: sem o aparelho · item B1 bloqueado · sem anexo |",
    );
    assert_eq!(status(&p), "in_progress");
}

#[test]
fn cb10_rejection_with_only_blocks_is_refused() {
    let p = script();
    let args = with_marks(REJECT, "1:ok,B1:bloqueado");
    not_decided(&p, &args, "use --blocked");
    decide(&p, &REJECT);
    assert_eq!(states(&p), ["recusada"]);
}

#[cfg(all(feature = "painel", painel_bundle))]
#[test]
fn ct09_painel_shows_the_new_states_as_today() {
    use common::painel_http::{body_text, get_raw, start};
    let p = script();
    let painel = start(p.root());
    let shown = || {
        body_text(&get_raw(
            painel.address,
            "/api/tarefas/SPEC-001/TASK-01",
            None,
        ))
    };
    let expect = |status: &str, reason: &str| {
        let wanted = format!(
            r#""name":"protecao.png","kind":"manual","status":"{status}","reason":"{reason}""#
        );
        has(&shown(), &wanted);
    };
    expect("não gerada", "");
    let path = file(&p, "foto.png", b"foto");
    manual(&p, &["EV-02", "--attach", path.to_str().unwrap()]);
    expect("a conferir", "");
    decide(&p, &BLOCK);
    expect("a conferir", REASON);
}
