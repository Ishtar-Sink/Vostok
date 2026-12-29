//! Marcas por item do Deve: na conferência de evidências pelo chat e a coluna "Marcas" do conferencias.md (SPEC-105, RF-37, RF-38, RF-39, RF-42, CB-05 a CB-07, CT-31 a CT-33, CT-36).

mod common;

use common::closing::{add, project, start, PASSING};
use common::detail_fixture::{run, task_file, write_file};
use common::Project;
use vostok::commands::manual_attachment::{receive, store};
use vostok::commands::manual_progress::{Case, Origin, Stage};

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const HEADER: &str = "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |";
const VERIFICATION: &str = "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n  - Deve:\n    1. A saída traz o valor.\n    2. O código de saída é 0.\n    3. Nada mais aparece.\n- `velha.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n";
const ALL_OK: &str = "1:ok,2:ok,3:ok";

fn evidence(p: &Project, args: &[&str]) -> (bool, String, String) {
    let mut command = vec!["task", "evidence", "SPEC-001", "TASK-01"];
    command.extend(args);
    run(p, &command)
}

/// Roda `evidence` exigindo sucesso; devolve o stdout e o stderr.
fn accepted(p: &Project, args: &[&str]) -> (String, String) {
    let (ok, stdout, stderr) = evidence(p, args);
    assert!(ok, "{args:?}: {stdout}{stderr}");
    (stdout, stderr)
}

/// TASK-01 em execução com a EV-01 (`Deve:` de 3 itens) e a EV-02 (sem `Deve:`) a conferir.
fn reviewing() -> Project {
    let p = project("[print]");
    add(&p, "TASK-01", PASSING);
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), VERIFICATION);
    start(&p, "TASK-01");
    accepted(&p, &[]);
    p
}

fn reviews(p: &Project) -> String {
    task_file(p, "TASK-01", "conferencias.md")
}

fn rewrite_reviews(p: &Project, content: &str) {
    write_file(p, &format!("{TASK_DIR}/conferencias.md"), content);
}

fn row(p: &Project, id: &str) -> String {
    let start = format!("| {id} |");
    reviews(p)
        .lines()
        .rfind(|line| line.starts_with(&start))
        .unwrap_or_default()
        .to_string()
}

fn snapshot(p: &Project) -> [String; 3] {
    ["conferencias.md", "registro.md", "estado.yml"].map(|name| task_file(p, "TASK-01", name))
}

fn refused(p: &Project, args: &[&str], message: &str) {
    let before = snapshot(p);
    let (ok, _, stderr) = evidence(p, args);
    assert!(!ok, "{args:?} foi aceito: {stderr}");
    assert!(
        stderr.contains(message),
        "{args:?}: faltou {message:?} em {stderr}"
    );
    assert_eq!(before, snapshot(p), "{args:?} gravou algo: {stderr}");
}

#[test]
fn accept_with_every_item_marked_records_the_marks() {
    let p = reviewing();
    accepted(
        &p,
        &[
            "--reviewed",
            "EV-01",
            "--marcas",
            "1:ok, 3 : ok,2:na",
            "--motivo",
            "bate",
        ],
    );
    let content = reviews(&p);
    assert!(content.lines().any(|line| line == HEADER), "{content}");
    let line = row(&p, "EV-01");
    assert!(line.contains("| saida.txt | conferida |"), "{line}");
    assert!(line.ends_with("| chat | bate | 1:ok 2:na 3:ok |"), "{line}");
    accepted(&p, &["--undo", "EV-01", "--motivo", "engano"]);
    let line = row(&p, "EV-01");
    assert!(line.ends_with("| chat | engano |  |"), "{line}");
}

#[test]
fn reject_starts_the_reason_with_the_failed_items() {
    let cases = [
        (
            Some("1:ok,2:falhou"),
            "Item 2 falhou: saiu 1",
            "1:ok 2:falhou",
        ),
        (
            Some("3:falhou,1:ok,2:falhou"),
            "Itens 2, 3 falharam: saiu 1",
            "1:ok 2:falhou 3:falhou",
        ),
        (Some("1:ok"), "saiu 1", "1:ok"),
        (None, "saiu 1", ""),
    ];
    for (marks, reason, cell) in cases {
        let p = reviewing();
        let mut args = vec!["--rejected", "EV-01", "--motivo", "saiu 1"];
        if let Some(marks) = marks {
            args.extend(["--marcas", marks]);
        }
        let (stdout, _) = accepted(&p, &args);
        assert!(stdout.contains(&format!("recusada: {reason}")), "{stdout}");
        let line = row(&p, "EV-01");
        assert!(line.contains("| recusada |"), "{line}");
        assert!(
            line.ends_with(&format!("| chat | {reason} | {cell} |")),
            "{marks:?}: {line}"
        );
    }
}

#[test]
fn accept_without_every_mark_or_with_a_failure_is_refused() {
    let p = reviewing();
    refused(&p, &["--reviewed", "EV-01"], "sem marca: 1, 2, 3");
    let cases = [
        ("1:ok,2:ok", "sem marca: 3"),
        ("1:ok,2:ok,3:falhou", "com falha nos itens: 3"),
    ];
    for (marks, message) in cases {
        refused(&p, &["--reviewed", "EV-01", "--marcas", marks], message);
    }
}

#[test]
fn invalid_marks_are_refused_without_recording() {
    let p = reviewing();
    let cases = [
        ("9:ok", "não tem o item 9 no 'Deve:' (itens de 1 a 3)"),
        (
            "1:talvez",
            "marca inválida no item 1: 'talvez' (use ok, falhou, na ou bloqueado)",
        ),
        ("1:ok,1:na", "item 1 repetido nas marcas"),
        ("0:ok", "item inválido nas marcas: '0'"),
        ("+1:ok", "item inválido nas marcas: '+1'"),
        ("1ok", "marcas fora do formato: '1ok'"),
        ("", "marcas fora do formato: ''"),
    ];
    for (marks, message) in cases {
        let option = format!("--marcas={marks}");
        refused(&p, &["--reviewed", "EV-01", &option], message);
        refused(
            &p,
            &["--rejected", "EV-01", "--motivo", "x", &option],
            message,
        );
    }
}

#[test]
fn evidence_without_deve_is_reviewed_without_marks() {
    let p = reviewing();
    refused(
        &p,
        &["--reviewed", "EV-02", "--marcas", "1:ok"],
        "não tem 'Deve:'",
    );
    accepted(&p, &["--reviewed", "EV-02", "--motivo", "confere"]);
    let line = row(&p, "EV-02");
    assert!(line.ends_with("| chat | confere |  |"), "{line}");
}

#[test]
fn old_file_without_the_column_is_read_and_migrated() {
    let p = reviewing();
    accepted(&p, &["--reviewed", "EV-02", "--motivo", "confere"]);
    let kept = row(&p, "EV-02");
    let old = reviews(&p)
        .replace(" Texto | Marcas |", " Texto |")
        .replace(
            "|---|---|---|---|---|---|---|---|",
            "|---|---|---|---|---|---|---|",
        )
        .replace("| confere |  |", "| confere |");
    assert!(!old.contains("Marcas"), "{old}");
    assert!(old.contains("| chat | confere |\n"), "{old}");
    rewrite_reviews(&p, &old);
    let (_, stderr) = accepted(&p, &["--reviewed", "EV-01", "--marcas", ALL_OK]);
    assert!(!stderr.contains("inválida"), "{stderr}");
    let content = reviews(&p);
    assert!(content.lines().any(|line| line == HEADER), "{content}");
    assert!(kept.ends_with("| confere |  |"), "{kept}");
    assert_eq!(row(&p, "EV-02"), kept);
}

#[test]
fn row_with_a_broken_marks_cell_is_ignored_with_the_warning() {
    let p = reviewing();
    accepted(&p, &["--reviewed", "EV-02", "--motivo", "confere"]);
    let broken = reviews(&p).replace("| confere |  |", "| confere | 1:talvez |");
    assert!(broken.contains("1:talvez"), "{broken}");
    rewrite_reviews(&p, &broken);
    let (_, stderr) = accepted(&p, &["--reviewed", "EV-01", "--marcas", ALL_OK]);
    assert!(
        stderr.contains("Aviso: conferencias.md de TASK-01, linha 3 inválida, ignorada:"),
        "{stderr}"
    );
    assert_eq!(row(&p, "EV-02"), "");
}

#[test]
fn marks_go_with_a_single_review() {
    let p = reviewing();
    let marks = ["--marcas", "1:ok"];
    let cases: [(&[&str], &str); 5] = [
        (&[], "--marcas vale só com --reviewed ou --rejected"),
        (
            &["--reviewed", "EV-01", "--reviewed", "EV-02"],
            "--marcas vale para uma evidência por vez",
        ),
        (&["--undo", "EV-01", "--motivo", "x"], "cannot be used with"),
        (&["--antecipada"], "cannot be used with"),
        (
            &["--reviewed", "EV-01", "--origem", "autonoma"],
            "cannot be used with",
        ),
    ];
    for (args, message) in cases {
        refused(&p, &[args, &marks].concat(), message);
    }
}

#[test]
fn batch_with_an_unmarked_evidence_records_nothing() {
    let p = reviewing();
    refused(
        &p,
        &["--reviewed", "EV-02", "--reviewed", "EV-01"],
        "sem marca: 1, 2, 3",
    );
}

/// Dá o aval da spec, com a conferência das evidências pelo Coordenador.
fn grant_to_coordinator(p: &Project) {
    write_file(
        p,
        "vostok/work/specs/refined/SPEC-001-x.md",
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: planned\n---\n\n# X\n",
    );
    let path = p.harness().join("config/autonomy.yml");
    let config = std::fs::read_to_string(&path).unwrap();
    let changed = config.replace("evidence_review: usuario", "evidence_review: coordenador");
    assert_ne!(config, changed);
    std::fs::write(&path, changed).unwrap();
    let (ok, stdout, stderr) = run(
        p,
        &[
            "spec",
            "autonomy",
            "grant",
            "SPEC-001",
            "--ate",
            "implemented",
            "--motivo",
            "conduz",
        ],
    );
    assert!(ok, "{stdout}{stderr}");
}

#[test]
fn autonomous_review_goes_without_marks() {
    let p = reviewing();
    grant_to_coordinator(&p);
    accepted(&p, &["--reviewed", "EV-01", "--origem", "autonoma"]);
    let line = row(&p, "EV-01");
    assert!(line.contains("| autonoma |"), "{line}");
    assert!(line.ends_with("| autonoma |  |  |"), "{line}");
}

/// `reviewing` com uma EV-03 manual, sem `Deve:` e sem arquivo.
fn reviewing_manual_without_file() -> Project {
    let p = project("[print]");
    add(&p, "TASK-01", PASSING);
    let manual = "- `aparelho.png` (manual): foto do aparelho\n  - Prova: o aviso aparece.\n  - Trecho: o aviso.\n  - Falha: sem aviso.\n";
    let text = format!("{VERIFICATION}{manual}");
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), &text);
    start(&p, "TASK-01");
    accepted(&p, &[]);
    p
}

#[test]
fn ct06_only_the_user_accepts_without_attachment() {
    let p = reviewing_manual_without_file();
    accepted(&p, &["--reviewed", "EV-03"]);
    let line = row(&p, "EV-03");
    assert!(line.contains("| aparelho.png | conferida |"), "{line}");
    assert!(line.ends_with("| chat | sem anexo |  |"), "{line}");
    let p = reviewing_manual_without_file();
    accepted(&p, &["--reviewed", "EV-02"]);
    grant_to_coordinator(&p);
    refused(
        &p,
        &["--reviewed", "EV-03", "--origem", "autonoma"],
        "ainda não foi gerada; nada foi registrado",
    );
}

#[test]
fn ct06_agent_never_decides_a_case_with_attachment() {
    let p = reviewing_manual_without_file();
    let dir = p.root().join(TASK_DIR).join("evidencias");
    let case = Case::new(&dir, "aparelho.png", &[], &p.root().join("travas"));
    let incoming = receive(&case, "a.log", &mut &b"um"[..], 100).unwrap();
    store(&case, incoming, Stage::After, Origin::Agent).unwrap();
    accepted(&p, &["--reviewed", "EV-02"]);
    grant_to_coordinator(&p);
    refused(
        &p,
        &["--reviewed", "EV-03", "--origem", "autonoma"],
        "só o usuário decide o caso de teste manual",
    );
}
