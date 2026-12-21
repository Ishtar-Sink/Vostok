//! Skill de conferência, formato da evidência e persona QA Lead com os subitens novos e as marcas (SPEC-105, RF-40, RF-41, CT-34, CT-35).

use vostok::embedded;

const SUBITEMS: [&str; 5] = [
    "`Objetivo:`",
    "`Feito:`",
    "`Deve:`",
    "`Falha se:`",
    "`Bordas:`",
];
const FROM_TEST_CASES: &str = "resultados esperados dos casos de teste";

fn embedded_text(path: &str) -> String {
    let bytes = embedded::file(path).unwrap_or_else(|| panic!("{path} não embutido"));
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn review_evidence_shows_the_new_subitems_and_records_the_marks() {
    let content = embedded_text("skills/default/review-evidence/SKILL.md");
    assert_contains("review-evidence", &content, &SUBITEMS);
    assert_contains(
        "review-evidence",
        &content,
        &[
            "--reviewed <EV-NN> --marcas \"1:ok,2:na\"",
            "--rejected <EV-NN> --marcas \"1:ok,2:falhou\" --motivo",
            "--marcas \"1:ok,2:falhou,3:na\"",
            "num comando por evidência",
            "nenhuma com `falhou`",
            "nunca marque por conta própria",
            "[review-evidence-07]",
            "version: \"1.2.0\"",
        ],
    );
}

#[test]
fn format_asks_for_the_new_subitems_with_the_deve_from_the_test_cases() {
    let content = embedded_text("skills/default/approve-plan/references/formatos.md");
    assert_contains("formatos", &content, &SUBITEMS);
    assert_contains(
        "formatos",
        &content,
        &[
            FROM_TEST_CASES,
            "de 1 a 10 itens numerados",
            "não confunda com `Falha:`",
            "evidência sem `Deve:`",
        ],
    );
}

#[test]
fn qa_lead_asks_for_the_new_subitems_with_the_deve_from_the_test_cases() {
    let content = embedded_text("personas/qa-lead.md");
    assert_contains("qa-lead", &content, &SUBITEMS);
    assert_contains(
        "qa-lead",
        &content,
        &[FROM_TEST_CASES, "[persona/qa-lead-13]"],
    );
}
