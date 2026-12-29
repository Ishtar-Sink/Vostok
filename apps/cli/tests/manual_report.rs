//! Roteiro dos casos manuais pelo chat, com o andamento e a contagem (SPEC-135, RF-13, RF-17, CT-16).

mod common;

use std::fs;

use common::cancel_fixture::snapshot;
use common::detail_fixture::{task_file, write_file};
use common::manual_fixture::{
    attach, case, decide, has, lacks, refused, running, shown, OLD, PLAIN, SCRIPT, TASK, TASK_DIR,
};
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_progress::{Origin, DISCARDED};

const SCRIPT_BLOCK: &str = "#### EV-02: A ferramenta não se conecta

Evidência: resultado da ferramenta no aparelho (`protecao.png`)
Resultado: falta testar
Objetivo: provar que a proteção impede a depuração.

Preparar:
1. Instalar a versão de teste no aparelho.

Passos:
1. Abrir o aplicativo.
2. Tentar conectar a ferramenta.

Antes (a tarefa já começou sem este resultado; falta o motivo de não haver o antes):
A1. A ferramenta se conecta. [sem marca]
A2. O aplicativo abre. [sem marca]

Deve acontecer:
1. A ferramenta não se conecta. [ok]

Falha se: a ferramenta se conecta.

Casos de borda:
B1. O aplicativo segue abrindo. [bloqueado] Nota: sem o segundo aparelho

Anexos:
- depois/01-saida.log (agente)

#### EV-03";

const ACCEPT: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok"];

fn save_marks(p: &common::Project, marks: &str) {
    case(p, "protecao.png")
        .update(|progress| {
            progress.marks = Marks::parse_option(marks).unwrap();
            let note = "sem o segundo aparelho".to_string();
            progress.notes.insert("B1".to_string(), note);
            Ok(())
        })
        .unwrap();
}

#[test]
fn ct16_task_manual_prints_every_case_with_the_progress() {
    let other = PLAIN.replace("tela.png", "aviso.png");
    let p = running("[manual]", &[SCRIPT, PLAIN, &other]);
    decide(&p, &["--reviewed", "EV-03", "--marcas", "1:ok"]);
    let refusal = ["--rejected", "EV-04", "--motivo", "não abriu"];
    decide(&p, &[&refusal[..], &["--marcas", "1:falhou"]].concat());
    save_marks(&p, "1:ok,B1:bloqueado");
    attach(
        &case(&p, "protecao.png"),
        "saida.log",
        b"log",
        Origin::Agent,
    );
    let before = snapshot(&p);
    let text = shown(&p, &[]);
    has(&text, SCRIPT_BLOCK);
    has(&text, "Resultado: passou: sem anexo\n");
    has(
        &text,
        "Resultado: falhou: Item 1 falhou: não abriu · sem anexo\n",
    );
    let last = text.lines().last().unwrap();
    assert_eq!(last, "Casos: 1 passou, 1 falhou, 0 bloqueados, 1 falta");
    lacks(&text, "saida.txt");
    assert!(snapshot(&p) == before, "imprimir mudou arquivos");
}

#[test]
fn ct16_one_case_can_be_printed_alone() {
    let other = PLAIN.replace("tela.png", "aviso.png");
    let p = running("[manual]", &[SCRIPT, PLAIN, &other]);
    let text = shown(&p, &["EV-03"]);
    has(&text, "#### EV-03: A tela abre");
    lacks(&text, "#### EV-02");
    lacks(&text, "#### EV-04");
    has(
        &text,
        "Casos: 0 passaram, 0 falharam, 0 bloqueados, 3 faltam",
    );
    refused(&p, &["EV-01"], 1, "não é um caso de teste manual");
    refused(&p, &["EV-99"], 1, "não é um ID de evidência");
}

#[test]
fn ct16_count_follows_the_case_content() {
    let p = running("[manual]", &[PLAIN]);
    let found = case(&p, "tela.png");
    let attached = attach(&found, "foto.png", b"antes", Origin::User);
    decide(&p, &ACCEPT);
    has(
        &shown(&p, &[]),
        "Casos: 1 passou, 0 falharam, 0 bloqueados, 0 faltam",
    );
    let path = found.stage_folder(attached.stage).join(&attached.file);
    fs::write(&path, b"trocado").unwrap();
    let text = shown(&p, &[]);
    has(
        &text,
        "Casos: 0 passaram, 0 falharam, 0 bloqueados, 1 falta",
    );
    has(&text, "Resultado: falta testar");
    fs::remove_file(&path).unwrap();
    has(
        &shown(&p, &[]),
        "- depois/01-foto.png (usuario) (arquivo ausente)",
    );
}

#[test]
fn ct16_result_counts_when_manual_needs_no_review() {
    let p = running("[print]", &[PLAIN, OLD]);
    decide(&p, &ACCEPT);
    let photo = p.root().join(TASK_DIR).join("evidencias/foto.png");
    fs::write(&photo, b"foto").unwrap();
    let text = shown(&p, &[]);
    has(
        &text,
        "Resultado: vale o arquivo anexado; a conferência não foi pedida",
    );
    has(&text, "\n- foto.png\n");
    has(&text, "Casos: 1 passou, 0 falharam, 0 bloqueados, 0 faltam");
    fs::remove_file(&photo).unwrap();
    has(
        &shown(&p, &[]),
        "Casos: 1 passou, 0 falharam, 0 bloqueados, 1 falta",
    );
}

#[test]
fn ct16_task_without_manual_case_says_so() {
    let p = running("[manual]", &[]);
    let text = shown(&p, &[]);
    assert_eq!(text, "A tarefa TASK-01 não tem caso de teste manual.\n");
}

#[test]
fn ct16_broken_progress_does_not_hide_the_other_cases() {
    let p = running("[manual]", &[SCRIPT, PLAIN]);
    let path = format!("{TASK_DIR}/evidencias/manual/protecao.png/andamento.yml");
    write_file(&p, &path, "marks: 3\n");
    let text = shown(&p, &[]);
    has(&text, "2. Tentar conectar a ferramenta.");
    has(&text, "1. Abrir a tela.");
    let notice = text.lines().find(|line| line.starts_with("Aviso: "));
    has(notice.unwrap_or_default(), "andamento.yml ilegível");
    has(
        &text,
        "Casos: 0 passaram, 0 falharam, 0 bloqueados, 2 faltam",
    );
}

#[test]
fn ct16_changed_script_warns_in_every_call() {
    let p = running("[manual]", &[SCRIPT]);
    save_marks(&p, "1:ok");
    let changed = task_file(&p, TASK, "verificacao.md")
        .replace("Tentar conectar a ferramenta.", "Conectar pelo cabo.");
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), &changed);
    let warning = format!("Aviso: {DISCARDED}");
    has(&shown(&p, &[]), &warning);
    has(&shown(&p, &[]), &warning);
    has(
        &shown(&p, &["EV-02", "--before", "A1:falhou,A2:ok"]),
        DISCARDED,
    );
    lacks(&shown(&p, &[]), DISCARDED);
}
