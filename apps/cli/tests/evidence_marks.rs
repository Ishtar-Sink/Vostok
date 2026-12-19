//! Subitens novos da evidência: validação no plano e no ajuste, update e fila de conferência (SPEC-105, RF-32, RF-33, RF-34, RF-42, CB-10, CT-27 a CT-29).

mod common;

use common::detail_fixture::{fill_task, run, two_roots_project, write_file};
use common::{vostok_at, Project};
use tempfile::TempDir;
use vostok::support::config_list;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const VERIFY: &str = "```bash\necho passou\n```";
const EVIDENCE_HEAD: &str = "- `saida.txt` (automática): `echo ok`";
const RICH_HEAD: &str = "- `saida.txt` (automática): `echo ok`\n  - Título: Saída do eco\n  - Prova: o eco responde.\n  - Trecho: a linha `ok`.\n  - Falha: se aparecer `erro`, o eco quebrou.";
const RICH_TAIL: &str = "  - Objetivo: provar que o eco responde.\n  - Feito: o agente rodou o eco.\n  - Deve:\n    1. A saída traz ok.\n    2. O código de saída é 0.\n    3. Nada mais aparece.\n  - Falha se: a saída traz erro.\n  - Bordas: sem argumento, o eco imprime uma linha vazia.";
const OLD: &str = "- `velha.txt` (automática): `echo velha`\n  - Título: Saída antiga\n  - Prova: o eco antigo responde.\n  - Trecho: a linha `velha`.\n  - Falha: se aparecer `erro`, o eco antigo quebrou.";
const FIELDS: [&str; 5] = ["Objetivo", "Feito", "Deve", "Falha se", "Bordas"];

const MUST_ITEMS: &str =
    "    1. A saída traz ok.\n    2. O código de saída é 0.\n    3. Nada mais aparece.\n";

/// Plano de duas tarefas com a TASK-01 detalhada e `evidences` em "Evidências".
fn detailed(evidences: &str) -> Project {
    let p = two_roots_project();
    fill_task(&p, "TASK-01", "RF-01, CT-01");
    fill_task(&p, "TASK-02", "RF-02");
    write_file(
        &p,
        &format!("{TASK_DIR}/verificacao.md"),
        &format!(
            "### Baseline\n\n- `true`\n\n### Verificação\n\n{VERIFY}\n\n### Evidências\n\n{evidences}\n"
        ),
    );
    p
}

fn rich() -> String {
    format!("{RICH_HEAD}\n{RICH_TAIL}\n{OLD}")
}

/// Sucesso e stderr do `plan approve validate` e do `task adjust validate`.
fn validators(project: &Project) -> [(bool, String); 2] {
    [
        vec!["plan", "approve", "validate", "SPEC-001"],
        vec!["task", "adjust", "validate", "SPEC-001", "TASK-01"],
    ]
    .map(|args| {
        let (ok, _, stderr) = run(project, &args);
        (ok, stderr)
    })
}

#[test]
fn rich_and_old_evidences_are_accepted_by_both_validators() {
    let p = detailed(&rich());
    for (ok, stderr) in validators(&p) {
        assert!(ok, "{stderr}");
    }
}

/// Casos inválidos do CT-28: o fim do subitem trocado e o fim da mensagem esperada.
fn invalid_cases() -> Vec<(String, String)> {
    let eleven: String = (1..=11).map(|n| format!("    {n}. Item {n}.\n")).collect();
    let tails = [
        (
            RICH_TAIL.replace(MUST_ITEMS, ""),
            format!("'Evidências' com 'Deve:' sem itens (use de 1 a 10 itens \"    1. texto\" abaixo dele): {EVIDENCE_HEAD}"),
        ),
        (
            RICH_TAIL.replace(MUST_ITEMS, &eleven),
            format!("'Evidências' com 'Deve:' de mais de 10 itens (11): {EVIDENCE_HEAD}"),
        ),
        (
            RICH_TAIL.replace("  - Objetivo: provar que o eco responde.", "  - Objetivo:"),
            format!("'Evidências' com subitem 'Objetivo' vazio (escreva o texto depois de \"Objetivo: \"): {EVIDENCE_HEAD}"),
        ),
        (
            RICH_TAIL.replace("  - Bordas: sem argumento, o eco imprime uma linha vazia.", "  - Bordas: "),
            format!("'Evidências' com subitem 'Bordas' vazio (escreva o texto depois de \"Bordas: \"): {EVIDENCE_HEAD}"),
        ),
        (
            RICH_TAIL.replace("  - Deve:\n", "  - Deve: texto\n"),
            format!("'Evidências' com 'Deve:' com texto na própria linha (use \"  - Deve:\" e os itens numerados abaixo dele): {EVIDENCE_HEAD}"),
        ),
        (
            RICH_TAIL
                .replace("    2. O código", "    3. O código")
                .replace("    3. Nada", "    4. Nada"),
            "'Evidências' com item do 'Deve:' fora da sequência (esperado 2.): 3. O código de saída é 0.".to_string(),
        ),
        (
            RICH_TAIL.replace("    2. O código de saída é 0.", "    2."),
            "'Evidências' com item do 'Deve:' vazio: 2.".to_string(),
        ),
    ];
    tails
        .into_iter()
        .map(|(tail, message)| (format!("{RICH_HEAD}\n{tail}"), message))
        .collect()
}

#[test]
fn invalid_rich_subitems_are_refused_by_both_validators() {
    for (evidence, message) in invalid_cases() {
        let p = detailed(&evidence);
        let path = p.root().join(format!("{TASK_DIR}/verificacao.md"));
        let before = std::fs::read_to_string(&path).unwrap();
        for (ok, stderr) in validators(&p) {
            assert!(!ok, "deveria recusar:\n{evidence}");
            assert!(
                stderr.lines().any(|line| line.ends_with(&message)),
                "sem a mensagem {message:?}:\n{stderr}"
            );
            assert!(
                !stderr.lines().any(|line| line.contains("fora do formato")),
                "{stderr}"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        }
    }
}

#[test]
fn falha_se_does_not_replace_falha() {
    let head = RICH_HEAD.replace("\n  - Falha: se aparecer `erro`, o eco quebrou.", "");
    let p = detailed(&format!("{head}\n{RICH_TAIL}"));
    let (ok, _, stderr) = run(&p, &["plan", "approve", "validate", "SPEC-001"]);
    assert!(!ok);
    let message = format!("'Evidências' com evidência sem o subitem 'Falha': {EVIDENCE_HEAD}");
    assert!(
        stderr.lines().any(|line| line.ends_with(&message)),
        "{stderr}"
    );
    assert!(
        !stderr.lines().any(|line| line.contains("desconhecido")),
        "{stderr}"
    );
}

/// Quantas vezes cada item de `FIELDS` aparece em `evidence_optional_fields`.
fn field_counts(config: &std::path::Path) -> Vec<usize> {
    let list = config_list(config, "evidence_optional_fields").unwrap();
    FIELDS
        .iter()
        .map(|field| list.iter().filter(|item| item == field).count())
        .collect()
}

#[test]
fn update_adds_the_rich_evidence_fields() {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "claude-code"])
        .assert()
        .success();
    let config = dir.path().join("vostok/config/tasks.yml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    for field in FIELDS {
        text = text.replace(&format!("  - {field}\n"), "");
    }
    std::fs::write(&config, text).unwrap();
    let first = vostok_at(dir.path()).arg("update").output().unwrap();
    assert!(first.status.success());
    let stdout = String::from_utf8(first.stdout).unwrap();
    for field in FIELDS {
        assert!(
            stdout.contains(&format!("evidence_optional_fields: {field}")),
            "{stdout}"
        );
    }
    assert_eq!(field_counts(&config), vec![1; 5]);
    let second = vostok_at(dir.path()).arg("update").output().unwrap();
    assert!(second.status.success());
    let stdout = String::from_utf8(second.stdout).unwrap();
    assert!(
        !stdout.contains("evidence_optional_fields: Objetivo"),
        "{stdout}"
    );
    assert_eq!(field_counts(&config), vec![1; 5]);
}

#[cfg(feature = "painel")]
mod queue {
    use super::common::detail_fixture::{set_config, set_status};
    use super::*;
    use serde_json::{json, Value};
    use vostok::harness::Harness;
    use vostok::painel::read::route;
    use vostok::painel::Painel;

    /// Fila de conferência com a TASK-01 aguardando conferência e `evidences` em "Evidências".
    fn queue_of(evidences: &str) -> Value {
        let p = detailed(evidences);
        set_config(&p, "evidence_review_kinds", "[automática]");
        set_status(&p, "TASK-01", "awaiting_review");
        write_file(&p, &format!("{TASK_DIR}/evidencias/saida.txt"), "ok\n");
        write_file(&p, &format!("{TASK_DIR}/evidencias/velha.txt"), "velha\n");
        let painel = Painel::new(&Harness { root: p.harness() }).unwrap();
        let reply = route(&painel, &["api", "conferencia"], "").unwrap();
        assert_eq!(reply.status, 200);
        serde_json::from_slice(&reply.body).unwrap()
    }

    #[test]
    fn queue_brings_the_rich_subitems_and_an_empty_must_for_old_evidences() {
        let queue = queue_of(&rich());
        let task = queue["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|task| task["task"] == "TASK-01")
            .unwrap();
        let evidence = |id: &str| {
            task["evidences"]
                .as_array()
                .unwrap()
                .iter()
                .find(|evidence| evidence["id"] == id)
                .unwrap()
                .clone()
        };
        let rich = evidence("EV-01");
        assert_eq!(
            rich["notes"],
            json!({"proof": "o eco responde.", "excerpt": "a linha `ok`.", "failure": "se aparecer `erro`, o eco quebrou.", "objective": "provar que o eco responde.", "done": "o agente rodou o eco.", "failsIf": "a saída traz erro.", "edges": "sem argumento, o eco imprime uma linha vazia."})
        );
        assert_eq!(
            rich["must"],
            json!([
                "A saída traz ok.",
                "O código de saída é 0.",
                "Nada mais aparece."
            ])
        );
        let old = evidence("EV-02");
        assert_eq!(
            old["notes"],
            json!({"proof": "o eco antigo responde.", "excerpt": "a linha `velha`.", "failure": "se aparecer `erro`, o eco antigo quebrou."})
        );
        assert_eq!(old["must"], json!([]));
    }
}
