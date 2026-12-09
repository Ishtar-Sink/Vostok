//! O atalho conduct-spec, que manda seguir a skill conduct com o ID da spec (SPEC-103).

use vostok::embedded;

fn text(path: &str) -> String {
    String::from_utf8(embedded::file(path).unwrap().to_vec()).unwrap()
}

fn skill() -> String {
    text("skills/default/conduct-spec/SKILL.md")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn conduct_spec_is_a_shortcut_to_conduct() {
    let content = skill();
    assert_contains(
        "conduct-spec",
        &content,
        &[
            "skill `conduct`",
            "ID da spec",
            "Sem o ID da spec",
            "nunca escolha a spec",
            "Sem destino, use `implemented`",
            "vostok context load --skill conduct-spec",
        ],
    );
    assert!(content.lines().count() <= 40, "o atalho passa de 40 linhas");
}

#[test]
fn conduct_spec_has_no_copied_aval_section_nor_old_commands() {
    let content = skill();
    for absent in [
        "vostok spec autonomy",
        "vostok project autonomy",
        "## Sob o aval",
    ] {
        assert!(!content.contains(absent), "não deve conter `{absent}`");
    }
}

#[test]
fn conduct_spec_keeps_its_catalog_line() {
    let catalog = text("context/skill-catalog.md");
    let line = catalog
        .lines()
        .find(|line| line.starts_with("| conduct-spec |"))
        .expect("catálogo sem a linha da conduct-spec");
    assert!(line.contains("`../skills/default/conduct-spec`"));
    assert!(line.contains("conduct"));
}
