//! Classificação do catálogo das Configurações em nove categorias (SPEC-117, RF-86, RF-87, CT-63, CB-31).

use vostok::settings_catalog::{self, CatalogEntry, FILES};
use vostok::settings_catalog_class::{file_default, Level, CATEGORIES};

/// Os problemas da classificação, um por defeito, cada um com a chave citada.
fn problems(entries: &[CatalogEntry]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in entries {
        if !CATEGORIES
            .iter()
            .any(|category| category.name == entry.category)
        {
            found.push(format!("{}: sem categoria", entry.key));
        }
        match (entry.level, entry.subgroup) {
            (Level::Advanced, None) => found.push(format!("{}: avançada sem subgrupo", entry.key)),
            (Level::Essential, Some(_)) => {
                found.push(format!("{}: essencial com subgrupo", entry.key))
            }
            _ => {}
        }
    }
    found
}

fn entry(key: &str) -> CatalogEntry {
    *settings_catalog::find(key).unwrap_or_else(|| panic!("sem {key}"))
}

#[test]
fn categories_are_the_nine_in_the_order_of_the_screen() {
    let found: Vec<(&str, &str, &str)> = CATEGORIES
        .iter()
        .map(|category| (category.name, category.anchor, category.summary))
        .collect();
    assert_eq!(
        found,
        [
            ("Painel e projeto", "painel", "Porta, ferramenta de IA"),
            (
                "Agentes e modelos",
                "agentes",
                "Modelos, subagentes, turnos"
            ),
            ("Revisões", "revisoes", "Liga e desliga, rodadas"),
            ("Condução", "conducao", "Aval, push, release"),
            ("Execução", "execucao", "Falhas, regressão, build"),
            ("Evidências", "evidencias", "Conferência, cópia"),
            ("Documentos finais", "documentos", "Marca, cores, mídia"),
            ("Memória e contexto", "memoria", "Contexto, busca"),
            ("Pastas e formato", "formato", "Pastas, IDs, status, seções"),
        ]
    );
}

#[test]
fn every_key_has_category_level_and_subgroup_only_on_the_advanced() {
    let found = problems(settings_catalog::catalog());
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert_eq!(settings_catalog::catalog().len(), 235);
}

#[test]
fn panel_port_and_tool_are_essential_in_the_panel_category() {
    for key in ["main.panel_port", "main.harness.tool"] {
        let found = entry(key);
        assert_eq!(found.category, "Painel e projeto", "{key}");
        assert_eq!(found.level, Level::Essential, "{key}");
        assert_eq!(found.subgroup, None, "{key}");
    }
}

#[test]
fn formats_category_has_no_essential_key() {
    let essential: Vec<&str> = settings_catalog::catalog()
        .iter()
        .filter(|found| found.category == "Pastas e formato" && found.level == Level::Essential)
        .map(|found| found.key)
        .collect();
    assert!(essential.is_empty(), "{essential:?}");
}

#[test]
fn check_fails_citing_a_key_without_category_level_or_subgroup() {
    let base = entry("main.panel_port");
    let without_category = CatalogEntry {
        key: "main.chave_sem_categoria",
        category: "",
        ..base
    };
    let advanced_without_subgroup = CatalogEntry {
        key: "main.avancada_sem_subgrupo",
        level: Level::Advanced,
        subgroup: None,
        ..base
    };
    let essential_with_subgroup = CatalogEntry {
        key: "main.essencial_com_subgrupo",
        subgroup: Some("Harness"),
        ..base
    };
    assert_eq!(
        problems(&[without_category]),
        ["main.chave_sem_categoria: sem categoria"]
    );
    assert_eq!(
        problems(&[advanced_without_subgroup]),
        ["main.avancada_sem_subgrupo: avançada sem subgrupo"]
    );
    assert_eq!(
        problems(&[essential_with_subgroup]),
        ["main.essencial_com_subgrupo: essencial com subgrupo"]
    );
}

#[test]
fn panel_port_is_the_first_essential_of_the_panel_category() {
    let first = settings_catalog::catalog()
        .iter()
        .find(|found| found.category == "Painel e projeto" && found.level == Level::Essential)
        .map(|found| found.key);
    assert_eq!(first, Some("main.panel_port"));
}

#[test]
fn file_default_is_the_category_of_the_first_key_of_the_file() {
    for file in FILES {
        let (category, subgroup) =
            file_default(file).unwrap_or_else(|| panic!("sem padrão: {file}"));
        let first = settings_catalog::catalog()
            .iter()
            .find(|found| found.file == file)
            .unwrap_or_else(|| panic!("sem chave: {file}"));
        assert_eq!(first.category, category, "{file}");
        assert!(!subgroup.is_empty(), "{file}");
    }

    assert_eq!(
        file_default("documents.yml"),
        Some(("Documentos finais", "Tema"))
    );
    assert_eq!(file_default("outro.yml"), None);
}
