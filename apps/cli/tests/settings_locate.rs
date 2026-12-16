//! Caminho de Configurações que a trava do agente indica: `settings_catalog::locate` (SPEC-117, RF-87, CT-64).

use vostok::settings_catalog::{locate, Location};

fn at(file: &str, key: Option<&str>) -> (String, String) {
    let Location { panel_path, url } = locate(file, key);
    (panel_path, url)
}

#[test]
fn locate_essential_key_gives_category_and_label() {
    assert_eq!(
        at("main.yml", Some("panel_port")),
        (
            "Configurações › Painel e projeto › Porta do painel".to_string(),
            "/configuracoes#main.panel_port".to_string()
        )
    );
}

#[test]
fn locate_advanced_key_gives_its_category() {
    assert_eq!(
        at("main.yml", Some("paths.specs")),
        (
            "Configurações › Pastas e formato › Pasta das specs".to_string(),
            "/configuracoes#main.paths.specs".to_string()
        )
    );
}

#[test]
fn locate_file_without_key_gives_the_default_category() {
    assert_eq!(
        at("documents.yml", Some("font.body")),
        (
            "Configurações › Documentos finais".to_string(),
            "/configuracoes#documents".to_string()
        )
    );
    assert_eq!(
        at("autonomy.yml", None),
        (
            "Configurações › Condução".to_string(),
            "/configuracoes#autonomy".to_string()
        )
    );
}
