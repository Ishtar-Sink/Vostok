//! Volta do caso manual para teste e as rodadas anteriores guardadas (SPEC-135, RF-15, RF-16, CT-15).

mod common;

use std::fs;
use std::path::PathBuf;

use common::closing::SPEC;
use common::detail_fixture::{run, task_file, write_file};
use common::manual_fixture::*;
use common::Project;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_progress::Origin;

const REJECT: [&str; 6] = [
    "--rejected",
    "EV-02",
    "--motivo",
    "conectou",
    "--marcas",
    "1:falhou",
];
const ACCEPT: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"];
const ACCEPT_OLD: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok"];
const NEW_TEST: &str = "Peça o novo teste ao usuário: vostok task manual SPEC-001 TASK-01";

fn progress(p: &Project, name: &str) -> String {
    fs::read_to_string(inside(p, name, "andamento.yml")).unwrap_or_default()
}

fn photo(p: &Project) -> PathBuf {
    p.root().join(TASK_DIR).join("evidencias/foto.png")
}

#[test]
fn ct15_fixed_cases_return_with_the_round_kept() {
    let (notice, menu) = (
        PLAIN.replace("tela.png", "aviso.png"),
        PLAIN.replace("tela.png", "menu.png"),
    );
    let p = running("[manual]", &[SCRIPT, PLAIN, &notice, &menu]);
    attach(&case(&p, "protecao.png"), "foto.png", b"um", Origin::User);
    decide(&p, &REJECT);
    decide(&p, &["--blocked", "EV-03", "--motivo", "sem o aparelho"]);
    for id in ["EV-04", "EV-05"] {
        decide(&p, &["--reviewed", id, "--marcas", "1:ok"]);
    }
    let returned = format!("Voltaram para teste: EV-02 protecao.png (rodada 1 guardada), EV-03 tela.png (rodada 1 guardada). {NEW_TEST}");
    has(&corrected(&p), &returned);
    let kept = round(&p, "protecao.png", 1);
    for part in ["recusada", "Item 1 falhou: conectou", "1:falhou"] {
        has(&kept, part);
    }
    has(&round(&p, "tela.png", 1), "bloqueada");
    let moved = inside(&p, "protecao.png", "rodadas/1/depois/01-foto.png");
    assert_eq!(fs::read(moved).unwrap(), b"um");
    assert!(!inside(&p, "protecao.png", "depois/01-foto.png").exists());
    has(
        &row(&p, "EV-02"),
        "| corrigido depois da recusa: Item 1 falhou: conectou |",
    );
    has(
        &row(&p, "EV-03"),
        "| o código mudou depois do bloqueio: sem o aparelho |",
    );
    let marks = ["EV-02", "EV-03", "EV-04", "EV-05"].map(|id| state(&p, id));
    assert_eq!(marks, ["retirada", "retirada", "conferida", "conferida"]);
    ahead(&p);
    has(&reviews(&p), "EV-02 (falta testar)");
    shown(&p, &["EV-04", "--retest", "mesma tela"]);
    assert_eq!(state(&p, "EV-04"), "retirada");
    assert_eq!(state(&p, "EV-05"), "conferida");
}

#[test]
fn ct15_check_without_a_code_change_returns_nothing() {
    let p = running("[manual]", &[SCRIPT]);
    decide(&p, &REJECT);
    let before = task_file(&p, TASK, "conferencias.md");
    lacks(&checked(&p), "Voltaram para teste");
    assert_eq!(task_file(&p, TASK, "conferencias.md"), before);
    has(&corrected(&p), "(rodada 1 guardada)");
    assert!(!round(&p, "protecao.png", 1).is_empty());
    lacks(&checked(&p), "Voltaram para teste");
    assert!(round(&p, "protecao.png", 2).is_empty());
}

#[test]
fn ct15_failed_check_returns_nothing() {
    let p = written("[manual]", &[SCRIPT]);
    replace(&p, "```bash\ntrue\n```", "```bash\ntest ! -e novo.txt\n```");
    start_without_comparison(&p);
    decide(&p, &[]);
    decide(&p, &REJECT);
    fix(&p, "novo\n");
    let (ok, stdout, _) = check(&p);
    assert!(!ok, "{stdout}");
    assert_eq!(state(&p, "EV-02"), "recusada");
    assert!(!inside(&p, "protecao.png", "rodadas").exists());
}

#[test]
fn ct15_second_failure_makes_the_second_round() {
    let p = running("[manual]", &[SCRIPT]);
    decide(&p, &REJECT);
    corrected(&p);
    decide(&p, &["--rejected", "EV-02", "--motivo", "travou"]);
    fix(&p, "outro\n");
    let (_, stdout, stderr) = run(&p, &["task", "wave", "close", SPEC, "1"]);
    has(&round(&p, "protecao.png", 1), "conectou");
    let second = round(&p, "protecao.png", 2);
    assert!(second.contains("travou"), "{second}\n{stdout}{stderr}");
    lacks(&second, "conectou");
}

#[test]
fn ct15_decision_without_the_code_print_counts_as_changed() {
    let p = running("[manual]", &[SCRIPT]);
    decide(&p, &REJECT);
    let text = progress(&p, "protecao.png");
    let is_print = |line: &&str| line.starts_with("tested_code:");
    assert!(text.lines().any(|line| is_print(&line)), "{text}");
    let old: Vec<&str> = text.lines().filter(|line| !is_print(line)).collect();
    let path = inside(&p, "protecao.png", "andamento.yml");
    fs::write(path, format!("{}\n", old.join("\n"))).unwrap();
    has(&checked(&p), "EV-02 protecao.png (rodada 1 guardada)");
}

#[test]
fn ct15_interrupted_move_is_finished_by_the_next_check() {
    let p = running("[manual]", &[SCRIPT]);
    attach(&case(&p, "protecao.png"), "foto.png", b"um", Origin::User);
    decide(&p, &REJECT);
    corrected(&p);
    let kept = inside(&p, "protecao.png", "rodadas/1/depois/01-foto.png");
    let left = inside(&p, "protecao.png", "depois/01-foto.png");
    fs::rename(&kept, &left).unwrap();
    checked(&p);
    assert!(kept.is_file() && !left.exists());
    fs::remove_file(&kept).unwrap();
    fs::write(&left, "outra").unwrap();
    checked(&p);
    assert!(!kept.exists());
    assert_eq!(fs::read(&left).unwrap(), b"outra");
}

#[test]
fn ct15_before_is_kept_in_the_new_round() {
    let p = running("[manual]", &[SCRIPT]);
    shown(&p, &["EV-02", "--before", "A1:ok,A2:ok"]);
    let path = file(&p, "antes.png", b"antes");
    let before = ["EV-02", "--attach", path.to_str().unwrap()];
    shown(&p, &[before.as_slice(), &["--stage", "before"]].concat());
    note(&p, "A1", "nota do antes");
    note(&p, "1", "nota do depois");
    decide(&p, &REJECT);
    corrected(&p);
    let text = progress(&p, "protecao.png");
    let print = text.lines().find(|line| line.starts_with("tested_code:"));
    assert_eq!(
        print.map(|line| line.replace(['"', ' '], "")).as_deref(),
        Some("tested_code:")
    );
    let progress = case(&p, "protecao.png").load().unwrap().progress;
    assert_eq!(progress.before.marks.cell(), "A1:ok A2:ok");
    assert_eq!(progress.notes.len(), 1, "{:?}", progress.notes);
    assert_eq!(progress.notes["A1"], "nota do antes");
    assert_eq!(progress.attachments.len(), 1);
    assert!(inside(&p, "protecao.png", "antes/01-antes.png").is_file());
    assert_eq!(progress.marks, Marks::default());
    has(&round(&p, "protecao.png", 1), "nota do depois");
    lacks(&shown(&p, &[]), "falta o motivo de não haver o antes");
}

/// OLD com a foto no caminho antigo, recusada.
fn old_rejected() -> Project {
    let p = running("[manual]", &[OLD]);
    fs::write(photo(&p), "foto").unwrap();
    decide(&p, &REJECT);
    p
}

const OLD_IN_ROUND: &str = "rodadas/1/depois/00-foto.png";

#[test]
fn ct15_old_file_goes_to_the_round() {
    let p = old_rejected();
    corrected(&p);
    let kept = inside(&p, "foto.png", OLD_IN_ROUND);
    assert_eq!(fs::read(kept).unwrap(), b"foto");
    assert!(!photo(&p).exists());
    ahead(&p);
    has(&reviews(&p), "EV-02 (falta testar)");
}

#[test]
fn ct15_same_file_saved_again_is_not_moved() {
    let p = old_rejected();
    corrected(&p);
    fs::write(photo(&p), "foto").unwrap();
    decide(&p, &ACCEPT_OLD);
    checked(&p);
    assert_eq!(state(&p, "EV-02"), "conferida");
    assert_eq!(fs::read(photo(&p)).unwrap(), b"foto");
    let kept = inside(&p, "foto.png", OLD_IN_ROUND);
    assert_eq!(fs::read(kept).unwrap(), b"foto");
}

#[test]
fn ct15_file_swapped_after_the_refusal_stays() {
    let p = old_rejected();
    fs::write(photo(&p), "foto nova").unwrap();
    fix(&p, "novo\n");
    ahead(&p);
    checked(&p);
    has(&round(&p, "foto.png", 1), "conectou");
    assert!(!inside(&p, "foto.png", OLD_IN_ROUND).exists());
    assert_eq!(fs::read(photo(&p)).unwrap(), b"foto nova");
    has(&reviews(&p), "| awaiting_review | EV-02 |");
    assert_ne!(field(&p, "evidence_result"), "passed");
}

#[test]
fn ct15_one_unreadable_case_does_not_stop_the_others() {
    let p = running("[manual]", &[SCRIPT, PLAIN]);
    decide(&p, &REJECT);
    decide(&p, &["--rejected", "EV-03", "--motivo", "não abriu"]);
    broken(&p, "protecao.png");
    fix(&p, "novo\n");
    let (ok, stdout, stderr) = check(&p);
    assert!(!ok, "{stdout}");
    has(&stderr, "EV-02 protecao.png");
    has(&stderr, "andamento.yml ilegível");
    has(&stdout, "Voltaram para teste: EV-03 tela.png");
    assert_eq!(state(&p, "EV-03"), "retirada");
    assert_eq!(state(&p, "EV-02"), "recusada");
}

#[test]
fn ct15_retest_returns_an_accepted_case() {
    let p = running("[manual]", &[SCRIPT]);
    ahead(&p);
    decide(&p, &ACCEPT);
    ahead(&p);
    assert_eq!(status(&p), "executed");
    let stdout = shown(&p, &["EV-02", "--retest", "trocou o aparelho"]);
    has(
        &stdout,
        "EV-02 protecao.png volta para teste (rodada 1 guardada).",
    );
    has(&round(&p, "protecao.png", 1), "conferida");
    assert_eq!(state(&p, "EV-02"), "retirada");
    assert_eq!(status(&p), "awaiting_review");
    assert_eq!(field(&p, "evidence_result"), "pending");
    has(&shown(&p, &[]), "Novo teste: trocou o aparelho");
    has(
        &task_file(&p, TASK, "registro.md"),
        "| novo teste | vostok | EV-02 protecao.png: trocou o aparelho |",
    );
}

#[test]
fn ct15_second_retest_with_the_same_reason_clears_the_marks() {
    let p = running("[manual]", &[SCRIPT]);
    let retest = ["EV-02", "--retest", "mesma tela"];
    decide(&p, &ACCEPT);
    shown(&p, &retest);
    case(&p, "protecao.png")
        .update(|progress| {
            progress.marks = Marks::parse_cell("1:ok").unwrap();
            Ok(())
        })
        .unwrap();
    note(&p, "1", "segunda nota");
    decide(&p, &[ACCEPT.as_slice(), &["--motivo", "de novo"]].concat());
    has(&shown(&p, &retest), "(rodada 2 guardada)");
    has(&round(&p, "protecao.png", 2), "segunda nota");
    let progress = case(&p, "protecao.png").load().unwrap().progress;
    assert_eq!(progress.marks, Marks::default());
    assert!(progress.notes.is_empty(), "{:?}", progress.notes);
}

#[test]
fn ct15_retest_refuses_what_is_not_accepted() {
    let p = running("[manual]", &[SCRIPT, PLAIN]);
    let retest = ["EV-02", "--retest", "de novo"];
    refused(&p, &retest, 1, "já está para testar");
    refused(&p, &["--retest", "de novo"], 2, "EV-NN");
    decide(&p, &REJECT);
    decide(&p, &["--blocked", "EV-03", "--motivo", "sem o aparelho"]);
    for id in ["EV-02", "EV-03"] {
        let args = [id, "--retest", "de novo"];
        refused(&p, &args, 1, "volta sozinho depois da correção");
        refused(&p, &args, 1, "--undo");
    }
    decide(&p, &ACCEPT);
    refused(&p, &["EV-02", "--retest", "  "], 1, "motivo");
    let state = task_file(&p, TASK, "estado.yml");
    let closed = state.replace(&format!("status: {}", status(&p)), "status: done");
    write_file(&p, &format!("{TASK_DIR}/estado.yml"), &closed);
    refused(&p, &retest, 1, "status 'done'");
}
