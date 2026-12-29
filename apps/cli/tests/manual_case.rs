//! Roteiro da evidência manual: listas aceitas, listas recusadas e a manual antiga (SPEC-135, RF-01 a RF-03, CT-01 a CT-03).

mod common;

use common::closing::{add, project, start, PASSING};
use common::detail_fixture::{detailed_evidences, run, task_file, validators, write_file};
use common::Project;
use vostok::commands::evidence_fields::evidence_lines;
use vostok::commands::manual_attachment::{receive, store};
use vostok::commands::manual_case::{read, Edges, ManualCase};
use vostok::commands::manual_progress::{Case, Origin, Stage};
use vostok::support::sha256_hex;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const HEAD: &str = "- `protecao.png` (manual): resultado da ferramenta no aparelho";
const REQUIRED: &str = "  - Título: A ferramenta não se conecta\n  - Prova: a proteção impede a depuração.\n  - Cobre: CT-01\n  - Trecho: o aviso de recusa.\n  - Falha: a ferramenta conecta.";
const SCRIPT: &str = "  - Objetivo: provar que a proteção impede a depuração.\n  - Preparar:\n    1. Instalar a versão de teste no aparelho.\n  - Passos:\n    1. Abrir o aplicativo.\n    2. Tentar conectar a ferramenta.\n  - Antes:\n    1. A ferramenta se conecta.\n  - Deve:\n    1. A ferramenta não se conecta.\n  - Falha se: a ferramenta lê a memória do aplicativo.\n  - Bordas:\n    1. O aplicativo segue abrindo sem a ferramenta.";
const OLD_TAIL: &str =
    "  - Deve:\n    1. A foto mostra o aviso.\n  - Bordas: sem rede, o aviso é o mesmo.";

fn manual(tail: &str) -> String {
    format!("{HEAD}\n{REQUIRED}\n{tail}")
}

/// `  - {field}:` com `count` itens numerados abaixo.
fn list(field: &str, count: usize) -> String {
    let items: Vec<String> = (1..=count)
        .map(|n| format!("    {n}. {field} {n}."))
        .collect();
    format!("  - {field}:\n{}", items.join("\n"))
}

fn texts(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn verification(p: &Project) -> String {
    task_file(p, "TASK-01", "verificacao.md")
}

fn assert_accepted(evidence: &str) {
    let p = detailed_evidences(evidence);
    let before = verification(&p);
    for (ok, stderr) in validators(&p) {
        assert!(ok, "{evidence}\n{stderr}");
    }
    assert_eq!(verification(&p), before);
}

fn assert_refused(evidence: &str, messages: &[String]) {
    let p = detailed_evidences(evidence);
    let before = verification(&p);
    for (ok, stderr) in validators(&p) {
        assert!(!ok, "deveria recusar:\n{evidence}");
        for message in messages {
            assert!(
                stderr.lines().any(|line| line.ends_with(message)),
                "sem a mensagem {message:?}:\n{stderr}"
            );
        }
    }
    assert_eq!(verification(&p), before);
}

#[test]
fn ct01_complete_script_is_accepted_by_both_validators() {
    assert_accepted(&manual(SCRIPT));
}

#[test]
fn ct01_each_list_is_read_in_order() {
    let text = manual(SCRIPT);
    let expected = ManualCase {
        prepare: texts(&["Instalar a versão de teste no aparelho."]),
        steps: texts(&["Abrir o aplicativo.", "Tentar conectar a ferramenta."]),
        before: texts(&["A ferramenta se conecta."]),
        must: texts(&["A ferramenta não se conecta."]),
        edges: Edges::Items(texts(&["O aplicativo segue abrindo sem a ferramenta."])),
    };
    assert_eq!(read(&evidence_lines(&text, "protecao.png")), expected);
}

#[test]
fn ct01_blank_lines_do_not_cut_the_script() {
    let text = manual(SCRIPT);
    let spaced = text
        .replace("    2. Tentar", "\n    2. Tentar")
        .replace("  - Antes:", "\n  - Antes:");
    assert_ne!(spaced, text);
    assert_eq!(
        read(&evidence_lines(&spaced, "protecao.png")),
        read(&evidence_lines(&text, "protecao.png"))
    );
    assert_eq!(
        read(&evidence_lines(&spaced, "protecao.png")).steps.len(),
        2
    );
}

#[test]
fn ct01_lists_at_the_limit_are_accepted() {
    let lists = [
        ("Preparar", 10),
        ("Passos", 20),
        ("Antes", 10),
        ("Deve", 10),
        ("Bordas", 10),
    ]
    .map(|(field, max)| list(field, max));
    assert_accepted(&manual(&lists.join("\n")));
}

/// Subitem malformado e o fim da mensagem esperada, para um subitem que só aceita lista.
fn malformed_lists(field: &str, max: usize) -> Vec<(String, String)> {
    let over = max + 1;
    vec![
        (
            format!("  - {field}:"),
            format!("'Evidências' com '{field}:' sem itens (use de 1 a {max} itens \"    1. texto\" abaixo dele): {HEAD}"),
        ),
        (
            format!("  - {field}: texto\n    1. Um."),
            format!("'Evidências' com '{field}:' com texto na própria linha (use \"  - {field}:\" e os itens numerados abaixo dele): {HEAD}"),
        ),
        (
            list(field, over),
            format!("'Evidências' com '{field}:' de mais de {max} itens ({over}): {HEAD}"),
        ),
        malformed_sequence(field),
        malformed_item(field),
        repeated_list(field),
    ]
}

fn malformed_sequence(field: &str) -> (String, String) {
    (
        format!("  - {field}:\n    1. Um.\n    3. Três."),
        format!(
            "'Evidências' com item do '{field}:' fora da sequência (esperado 2., veio 3.): {HEAD}"
        ),
    )
}

fn malformed_item(field: &str) -> (String, String) {
    (
        format!("  - {field}:\n    1. Um.\n    2."),
        format!("'Evidências' com item do '{field}:' vazio (2.): {HEAD}"),
    )
}

fn repeated_list(field: &str) -> (String, String) {
    (
        format!("{}\n{}", list(field, 1), list(field, 2)),
        format!("'Evidências' com '{field}:' repetido na mesma evidência: {HEAD}"),
    )
}

/// `Bordas:` também aceita frase: sem itens continua vazio, e o item depois da frase fica solto.
fn malformed_edges() -> Vec<(String, String)> {
    vec![
        (
            "  - Bordas:".to_string(),
            format!("'Evidências' com subitem 'Bordas' vazio (escreva o texto depois de \"Bordas: \"): {HEAD}"),
        ),
        (
            list("Bordas", 11),
            format!("'Evidências' com 'Bordas:' de mais de 10 itens (11): {HEAD}"),
        ),
        malformed_sequence("Bordas"),
        malformed_item("Bordas"),
        repeated_list("Bordas"),
    ]
}

#[test]
fn ct02_malformed_lists_are_refused_naming_evidence_and_field() {
    let cases = [("Preparar", 10), ("Passos", 20), ("Antes", 10)]
        .into_iter()
        .flat_map(|(field, max)| malformed_lists(field, max))
        .chain(malformed_edges());
    for (tail, message) in cases {
        assert_refused(&manual(&tail), &[message]);
    }
    assert_loose_item_refused();
}

/// O item depois da frase de `Bordas:` não pertence a lista nenhuma.
fn assert_loose_item_refused() {
    let p = detailed_evidences(&manual("  - Bordas: sem rede.\n    1. solto"));
    for (ok, stderr) in validators(&p) {
        assert!(!ok);
        assert!(
            stderr
                .lines()
                .any(|line| line.contains("fora do formato") && line.contains("1. solto")),
            "{stderr}"
        );
    }
}

#[test]
fn ct02_script_fields_outside_manual_are_refused() {
    let head = "- `protecao.png` (automática): `true`";
    let fields = ["Preparar", "Passos", "Antes"];
    let lists = fields.map(|field| list(field, 1)).join("\n");
    let messages = fields.map(|field| {
        format!("'Evidências' com '{field}:' em evidência que não é (manual), use o subitem só em evidência (manual): {head}")
    });
    assert_refused(&format!("{head}\n{REQUIRED}\n{lists}"), &messages);
    assert_accepted(&format!("{head}\n{REQUIRED}\n{}", list("Bordas", 2)));
}

#[test]
fn ct03_old_manual_evidence_keeps_the_same_result() {
    let text = manual(OLD_TAIL);
    assert_accepted(&text);
    let expected = ManualCase {
        must: texts(&["A foto mostra o aviso."]),
        edges: Edges::Sentence("sem rede, o aviso é o mesmo.".to_string()),
        ..ManualCase::default()
    };
    assert_eq!(read(&evidence_lines(&text, "protecao.png")), expected);
}

const EVIDENCE: [&str; 4] = ["task", "evidence", "SPEC-001", "TASK-01"];

/// TASK-01 em execução com a manual antiga e o arquivo dela, já pedida pelo `task evidence`.
fn old_manual_with_file() -> Project {
    let evidence = manual(OLD_TAIL).replace("protecao.png", "foto.txt");
    let p = project("[manual]");
    add(&p, "TASK-01", PASSING);
    write_file(
        &p,
        &format!("{TASK_DIR}/verificacao.md"),
        &format!("### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidence}\n"),
    );
    write_file(&p, &format!("{TASK_DIR}/evidencias/foto.txt"), "aviso\n");
    start(&p, "TASK-01");
    run(&p, &EVIDENCE);
    p
}

fn accept_old_manual(p: &Project) {
    let review = ["--reviewed", "EV-01", "--marcas", "1:ok"];
    let (ok, stdout, stderr) = run(p, &[EVIDENCE.as_slice(), &review].concat());
    assert!(ok, "{stdout}{stderr}");
}

#[test]
fn ct03_old_manual_evidence_is_reviewed_by_the_file_hash() {
    let p = old_manual_with_file();
    let before = verification(&p);
    accept_old_manual(&p);
    let reviews = task_file(&p, "TASK-01", "conferencias.md");
    let row = reviews.lines().last().unwrap_or_default();
    assert!(row.contains("| foto.txt | conferida |"), "{reviews}");
    assert!(row.contains(&sha256_hex(b"aviso\n")), "{reviews}");
    assert!(row.ends_with("| 1:ok |"), "{reviews}");
    assert_eq!(verification(&p), before);
    assert!(!p.root().join(TASK_DIR).join("evidencias/manual").exists());
    assert_eq!(
        read(&evidence_lines(&before, "foto.txt")).edges,
        Edges::Sentence("sem rede, o aviso é o mesmo.".to_string())
    );
}

fn with_saved_note(p: &Project) -> Case {
    let dir = p.root().join(TASK_DIR).join("evidencias");
    let text = verification(p);
    let lines = evidence_lines(&text, "foto.txt");
    let case = Case::new(&dir, "foto.txt", &lines, &p.root().join("travas"));
    case.update(|progress| {
        progress.notes.insert("1".to_string(), "nota".to_string());
        Ok(())
    })
    .unwrap();
    case
}

#[test]
fn ct11_old_manual_keeps_the_result_with_saved_progress() {
    let p = old_manual_with_file();
    accept_old_manual(&p);
    let case = with_saved_note(&p);
    assert!(case.folder().join("andamento.yml").is_file());
    let asks = |p: &Project| run(p, &EVIDENCE).1.contains("sem conferência humana");
    assert!(!asks(&p));
    write_file(&p, &format!("{TASK_DIR}/evidencias/foto.txt"), "outro\n");
    assert!(asks(&p));
}

#[test]
fn manual_is_a_reserved_evidence_name() {
    let p = detailed_evidences(&manual(SCRIPT).replace("`protecao.png`", "`manual`"));
    for (ok, stderr) in validators(&p) {
        assert!(!ok);
        assert!(
            stderr.contains("diferente de 'baseline', 'validation' e 'manual'"),
            "{stderr}"
        );
    }
}

#[test]
fn ct11_adjusting_the_text_keeps_the_result_of_the_old_file() {
    let p = old_manual_with_file();
    accept_old_manual(&p);
    with_saved_note(&p);
    let text = verification(&p);
    let changed = text.replace("  - Prova: ", "  - Prova: agora, ");
    assert_ne!(changed, text);
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), &changed);
    let adjust = ["task", "adjust", "record", "SPEC-001", "TASK-01", "prova"];
    let (ok, stdout, stderr) = run(&p, &adjust);
    assert!(ok, "{stdout}{stderr}");
    assert!(!stdout.contains("roteiro mudou"), "{stdout}");
    let reviews = task_file(&p, "TASK-01", "conferencias.md");
    assert!(!reviews.contains("| retirada |"), "{reviews}");
}

#[test]
fn unreadable_progress_keeps_the_evidence_waiting() {
    let p = old_manual_with_file();
    let progress = with_saved_note(&p).folder().join("andamento.yml");
    std::fs::write(progress, "marks: \"1:talvez\"\n").unwrap();
    let (ok, stdout, stderr) = run(&p, &["task", "reviews", "SPEC-001", "TASK-01"]);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("| EV-01 | - | - | - |"), "{stdout}");
}

#[test]
fn deleted_attachment_counts_as_missing() {
    let p = old_manual_with_file();
    std::fs::remove_file(p.root().join(TASK_DIR).join("evidencias/foto.txt")).unwrap();
    let case = with_saved_note(&p);
    let incoming = receive(&case, "a.log", &mut &b"um"[..], 100).unwrap();
    let (stored, _) = store(&case, incoming, Stage::After, Origin::User).unwrap();
    assert!(!run(&p, &EVIDENCE)
        .1
        .contains("Casos de teste manual sem resultado"));
    std::fs::remove_file(case.folder().join("depois").join(stored.file)).unwrap();
    let (_, stdout, _) = run(&p, &EVIDENCE);
    assert!(
        stdout.contains("Casos de teste manual sem resultado"),
        "{stdout}"
    );
}
