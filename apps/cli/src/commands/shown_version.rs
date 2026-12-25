//! Versão do conteúdo mostrado ao usuário: a aprovação só vale para o que ele viu.

use anyhow::{Error, Result};

use crate::commands::cycle::outcome::{Exit, Outcome, StopKind};
use crate::support::sha256_hex;

const VERSION_LENGTH: usize = 12;
const REFUSAL_CODE: u8 = 1;

pub fn version_of(content: &[u8]) -> String {
    sha256_hex(content)[..VERSION_LENGTH].to_string()
}

pub fn version_line(version: &str) -> String {
    format!("Versão: {version}")
}

/// Imprime a versão do conteúdo mostrado.
pub fn print_version(content: &[u8]) {
    println!("{}", version_line(&version_of(content)));
}

/// Texto da recusa, ou `None` quando `given` é a versão atual. `show_command` mostra o conteúdo.
pub fn refusal(current: &str, given: Option<&str>, show_command: &str) -> Option<String> {
    let Some(given) = given else {
        let reason = "a aprovação precisa da versão mostrada ao usuário";
        return Some(stop_text(show_command, reason));
    };
    if given == current {
        return None;
    }
    let next = format!("mostrar de novo ao usuário e aprovar com --version {current}");
    let reason = format!("a versão {given} não é a atual; o conteúdo mudou depois de mostrado");
    Some(format!(
        "{}\n{}",
        version_line(current),
        stop_text(&next, &reason)
    ))
}

/// Recusa com código 1 antes de qualquer gravação quando `given` não é a versão atual.
pub fn require(current: &str, given: Option<&str>, show_command: &str) -> Result<()> {
    let Some(text) = refusal(current, given, show_command) else {
        return Ok(());
    };
    print!("{text}");
    Err(Error::new(Exit(REFUSAL_CODE)))
}

fn stop_text(next: &str, reason: &str) -> String {
    Outcome::new(next).stopped(StopKind::User, reason).text()
}
