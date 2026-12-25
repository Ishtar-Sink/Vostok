//! Versão do conteúdo mostrado: cálculo, recusas e a ajuda dos testes que aprova com ela.

mod common;

use common::approval::version_in;
use vostok::commands::cycle::outcome::exit_status;
use vostok::commands::shown_version::{refusal, require, version_line, version_of};

const CURRENT: &str = "ba7816bf8f01";
const SHOW: &str = "vostok spec approve validate SPEC-001";

#[test]
fn version_is_the_first_12_hex_of_sha256() {
    assert_eq!(version_of(b"abc"), CURRENT);
    assert_eq!(version_of(b""), "e3b0c44298fc");
}

#[test]
fn version_repeats_for_same_content_and_changes_with_it() {
    let version = version_of("conteúdo".as_bytes());
    assert_eq!(version_of("conteúdo".as_bytes()), version);
    assert_ne!(version_of("conteúdo\n".as_bytes()), version);
    assert_eq!(version.len(), 12);
    assert!(version
        .chars()
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
}

#[test]
fn version_line_carries_the_label() {
    assert_eq!(version_line(CURRENT), "Versão: ba7816bf8f01");
}

#[test]
fn refusal_without_version_points_to_the_show_command() {
    let expected = "Parar: a aprovação precisa da versão mostrada ao usuário\n\
                    Próximo: vostok spec approve validate SPEC-001\n";
    assert_eq!(refusal(CURRENT, None, SHOW).as_deref(), Some(expected));
}

fn different_version_text(given: &str) -> String {
    format!(
        "Versão: ba7816bf8f01\n\
         Parar: a versão {given} não é a atual; o conteúdo mudou depois de mostrado\n\
         Próximo: mostrar de novo ao usuário e aprovar com --version ba7816bf8f01\n"
    )
}

#[test]
fn refusal_with_other_version_shows_the_current_one() {
    let text = refusal(CURRENT, Some("e3b0c44298fc"), SHOW);
    assert_eq!(text, Some(different_version_text("e3b0c44298fc")));
}

#[test]
fn refusal_with_malformed_version_shows_the_current_one() {
    for given in ["", "ba7816bf8f0", "ba7816bf8f01cf", "BA7816BF8F01"] {
        let text = refusal(CURRENT, Some(given), SHOW);
        assert_eq!(text, Some(different_version_text(given)), "{given:?}");
    }
}

#[test]
fn current_version_is_accepted() {
    assert_eq!(refusal(CURRENT, Some(CURRENT), SHOW), None);
    assert!(require(CURRENT, Some(CURRENT), SHOW).is_ok());
}

#[test]
fn refusal_exits_with_code_1() {
    for given in [None, Some("e3b0c44298fc")] {
        let error = require(CURRENT, given, SHOW).expect_err("deve recusar");
        assert_eq!(exit_status(&error), Some(1), "{given:?}");
    }
}

#[test]
fn helper_reads_the_last_shown_version() {
    let output = "Versão: e3b0c44298fc\ntexto\nVersão: ba7816bf8f01\nPróximo: aprovar\n";
    assert_eq!(version_in(output), CURRENT);
}
