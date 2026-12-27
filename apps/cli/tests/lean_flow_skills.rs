//! Regra e modelos do fluxo enxuto no harness instalado, como o `context load` os imprime
//! (SPEC-130, TASK-04).

mod common;

use common::vostok_at;
use tempfile::TempDir;
use vostok::output_budget::OUTPUT_LIMIT;

const SECTION: &str = "## Preciso de você";
const FILE_MARK: &str = "--- arquivo: ";
const RULES: &str = "rules/agent/responses.md";
const GENERAL: &str = "templates/responses/general.md";
const COMPLETION: &str = "templates/responses/completion.md";

fn installed_context() -> String {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "claude-code"])
        .assert()
        .success();
    let output = vostok_at(dir.path())
        .args(["context", "load"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn file_block<'a>(context: &'a str, path: &str) -> &'a str {
    let header = format!("{FILE_MARK}{path} ---");
    let start = context
        .find(&header)
        .unwrap_or_else(|| panic!("{path} fora do contexto"))
        + header.len();
    let rest = &context[start..];
    &rest[..rest.find(FILE_MARK).unwrap_or(rest.len())]
}

fn rule(context: &str) -> String {
    file_block(context, RULES)
        .lines()
        .find(|line| line.starts_with("[agent/responses-08]:"))
        .expect("regra [agent/responses-08] no contexto")
        .to_string()
}

#[track_caller]
fn assert_has(text: &str, expected: &[&str]) {
    for part in expected {
        assert!(text.contains(part), "falta '{part}' em:\n{text}");
    }
}

#[test]
fn ct19_general_and_completion_end_with_what_depends_on_the_user() {
    let context = installed_context();
    for path in [GENERAL, COMPLETION] {
        let block = file_block(&context, path);
        let titles: Vec<&str> = block
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect();
        assert_eq!(titles.last(), Some(&SECTION), "{path}");
        assert_eq!(titles.iter().filter(|line| **line == SECTION).count(), 1);
        assert!(block.trim_end().ends_with("#{NEEDS_USER}"), "{block}");
        assert_has(block, &["uma ação por item", "omita a seção inteira"]);
    }
    assert!(!file_block(&context, GENERAL).contains("NEXT_STEP"));
    assert!(context.chars().count() < OUTPUT_LIMIT);
    assert!(!context.contains("Continua:"));
}

#[test]
fn ct19_rule_repeats_the_item_until_it_is_resolved() {
    assert_has(
        &rule(&installed_context()),
        &[
            "só na seção `## Preciso de você`",
            "no fim da mensagem",
            "em toda mensagem até ser resolvido",
            "durante o trabalho",
            "[agent/responses-05]",
        ],
    );
}

#[test]
fn cb15_only_the_resolved_item_leaves_the_section() {
    assert_has(
        &rule(&installed_context()),
        &[
            "o item resolvido sai e os outros continuam",
            "Sugestão de próximo passo não entra",
        ],
    );
}
