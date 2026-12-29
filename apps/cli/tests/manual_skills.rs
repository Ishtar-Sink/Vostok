//! Orientação do teste manual no harness empacotado (SPEC-135, RF-18, CT-17).

use std::process::Command;

use vostok::commands::manual_case::{read, Edges};
use vostok::embedded;

const FORMATS: &str = "skills/default/approve-plan/references/formatos.md";
const FORMAT: &str = "skills/default/approve-plan/references/caso-manual.md";
const GUIDE: &str = "skills/default/execute-task/references/teste-manual.md";
const PERSONA: &str = "personas/qa-lead.md";
const RULE: &str = "rules/agent/evidence.md";
const EXECUTE: &str = "skills/default/execute-task/SKILL.md";
const FINISH: &str = "skills/default/finish-task/SKILL.md";
const REVIEW: &str = "skills/default/review-evidence/SKILL.md";
const ADJUST: &str = "skills/default/adjust-task/SKILL.md";
const CONDUCT: &str = "skills/default/conduct/SKILL.md";
const FINALIZE: &str = "skills/default/finalize-spec/SKILL.md";
const OUTSIDE_CHANGE: &str = "Correção só fora de \"Mudar\" não devolve o caso";

fn text(path: &str) -> String {
    let bytes = embedded::file(path).unwrap_or_else(|| panic!("{path} não está no pacote"));
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn has(path: &str, snippets: &[&str]) {
    let content = text(path);
    for snippet in snippets {
        assert!(content.contains(snippet), "{path}: falta `{snippet}`");
    }
}

fn line(path: &str, id: &str) -> String {
    let content = text(path);
    let found = content.lines().find(|line| line.starts_with(id));
    found
        .unwrap_or_else(|| panic!("{path}: falta a regra {id}"))
        .to_string()
}

fn has_in_line(path: &str, id: &str, snippets: &[&str]) {
    let rule = line(path, id);
    for snippet in snippets {
        assert!(rule.contains(snippet), "{id}: falta `{snippet}`");
    }
}

fn position(content: &str, snippet: &str) -> usize {
    let found = content.find(snippet);
    found.unwrap_or_else(|| panic!("falta `{snippet}`"))
}

fn help(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_vostok"))
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?} --help");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ct17_format_says_the_script_is_optional() {
    has(
        FORMATS,
        &[
            "a manual é opcional",
            "não pode ser automatizado",
            "approve-plan/references/caso-manual.md",
        ],
    );
    assert!(!text(FORMATS).contains("o que o usuário deve anexar"));
    has(
        FORMAT,
        &[
            "O roteiro é opcional",
            "O anexo é opcional",
            "Um caso de teste é uma evidência",
        ],
    );
}

#[test]
fn ct17_format_lists_the_items_and_the_marks() {
    let content = text(FORMAT);
    for start in [
        "| `Preparar:` | 1 a 10 |",
        "| `Passos:` | 1 a 20 |",
        "| `Antes:` | 1 a 10 |",
        "| `Deve:` | 1 a 10 |",
        "| `Bordas:` | uma frase ou 1 a 10 |",
    ] {
        let listed = content.lines().any(|line| line.starts_with(start));
        assert!(listed, "falta a linha `{start}`");
    }
    has(FORMAT, &["`ok`", "`falhou`", "`na`", "`bloqueado`"]);
}

#[test]
fn ct17_example_is_read_by_the_cli() {
    let content = text(FORMAT);
    let (_, after) = content.split_once("```markdown\n").unwrap();
    let (example, _) = after.split_once("\n```").unwrap();
    let case = read(&example.lines().collect::<Vec<_>>());
    let counts = [&case.prepare, &case.steps, &case.before, &case.must].map(Vec::len);
    assert_eq!(counts, [1, 1, 1, 1]);
    assert!(matches!(&case.edges, Edges::Items(items) if items.len() == 1));
}

#[test]
fn ct17_persona_writes_the_script_only_when_needed() {
    has_in_line(
        PERSONA,
        "[persona/qa-lead-16]",
        &["só para o que não pode ser automatizado", "caso-manual.md"],
    );
}

#[test]
fn ct17_rule_says_what_the_agent_does() {
    has_in_line(
        RULE,
        "[agent/evidence-07]",
        &[
            "prepara o ambiente",
            "acompanha os logs",
            "--from-agent",
            "nunca marca um item por ele, nem sob o aval",
            "nunca muda nem remove um anexo dele",
        ],
    );
}

#[test]
fn ct17_start_waits_for_the_answer_before_the_wave() {
    let content = text(EXECUTE);
    let start = position(&content, "O código 4 do");
    assert!(position(&content, "### 5. Executar a onda") < start);
    assert!(start < position(&content, "### 6. Consolidar"));
    let paragraph = content[start..].lines().next().unwrap();
    for snippet in [
        "antes de liberar as outras tarefas da onda",
        "--before",
        "--no-before",
        "repita o",
    ] {
        assert!(paragraph.contains(snippet), "falta `{snippet}`");
    }
}

#[test]
fn ct17_execute_task_asks_for_the_test() {
    has(
        EXECUTE,
        &[
            "Caso manual sem resultado: peça o teste",
            "--blocked <EV-NN> --motivo",
            "--retest",
            OUTSIDE_CHANGE,
            "vostok task manual QT-NNN",
        ],
    );
}

#[test]
fn ct17_finish_task_attaches_only_its_own_files() {
    has_in_line(
        FINISH,
        "[finish-task-07]",
        &["--from-agent", "Nunca marque um item pelo usuário"],
    );
    has(
        FINISH,
        &[
            "Caso manual sem resultado ou bloqueado",
            "--blocked <EV-NN>",
        ],
    );
}

#[test]
fn ct17_review_evidence_treats_the_manual_states() {
    has(
        REVIEW,
        &[
            "falta testar",
            "**Bloqueada:**",
            "--blocked <EV-NN>",
            "--retest",
            "`B1` o de `Bordas:`",
            OUTSIDE_CHANGE,
        ],
    );
}

#[test]
fn ct17_other_skills_know_the_manual_case() {
    has(ADJUST, &["caso-manual.md", "descarta as marcas já salvas"]);
    has(CONDUCT, &["só o usuário testa e decide, mesmo sob o aval"]);
    has(FINALIZE, &["caso manual sem resultado"]);
}

#[test]
fn ct17_guide_covers_the_whole_test() {
    let content = text(GUIDE);
    let titles = [
        "## Quem faz o quê",
        "## Teste de antes",
        "## Pedir o teste",
        "## Testar de novo",
    ];
    let places = titles.map(|title| position(&content, title));
    assert!(places.is_sorted(), "títulos fora de ordem: {places:?}");
    has(
        GUIDE,
        &[
            "--stage before",
            "--undo <EV-NN>",
            "caso decidido não recebe anexo",
            "`--version <hash>`",
            "**Aceito depois de uma recusa:**",
        ],
    );
}

#[test]
fn ct17_old_texts_are_gone() {
    let old = [
        "manuais sem arquivo",
        "Evidência manual sem arquivo",
        "sem arquivo; peça",
        "sem conferência humana",
        "que anexe cada arquivo",
        "um arquivo que o usuário anexa",
    ];
    for path in embedded::files() {
        if !path.ends_with(".md") {
            continue;
        }
        let content = text(&path);
        for snippet in old {
            assert!(!content.contains(snippet), "{path}: ainda traz `{snippet}`");
        }
    }
}

#[test]
fn ct17_links_reach_the_new_files() {
    has(EXECUTE, &["(references/teste-manual.md)"]);
    for path in [FINISH, REVIEW, CONDUCT] {
        has(path, &["(../execute-task/references/teste-manual.md)"]);
    }
    let map = text("config/context.yml");
    for path in [FORMAT, GUIDE] {
        assert!(!text(path).is_empty());
        assert!(!map.contains(path), "{path} está no mapa de contexto");
    }
}

#[test]
fn ct17_cited_options_exist() {
    let manual = help(&["task", "manual"]);
    for option in [
        "--attach",
        "--stage",
        "--from-agent",
        "--before",
        "--no-before",
        "--retest",
    ] {
        assert!(manual.contains(option), "task manual: falta {option}");
    }
    let evidence = help(&["task", "evidence"]);
    for option in [
        "--reviewed",
        "--rejected",
        "--blocked",
        "--undo",
        "--marcas",
        "--motivo",
    ] {
        assert!(evidence.contains(option), "task evidence: falta {option}");
    }
}
