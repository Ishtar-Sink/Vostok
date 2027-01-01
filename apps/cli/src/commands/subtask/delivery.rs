//! As recusas da frase de entrega do `green` (SPEC-136, RF-05).

use anyhow::{bail, Result};

const MAX_DELIVERY: usize = 200;

/// A frase aparada, pronta para gravar; `command` é o que o agente roda depois de corrigi-la.
pub(super) fn checked(given: Option<&str>, id: &str, command: &str) -> Result<String> {
    let Some(phrase) = given.map(str::trim) else {
        bail!("falta --delivery: diga em uma frase o que a {id} entregou; execute: {command}");
    };
    if phrase.is_empty() {
        bail!("--delivery vazia (0 caracteres); escreva uma frase de até {MAX_DELIVERY} caracteres; execute: {command}");
    }
    let length = phrase.chars().count();
    if phrase.chars().any(char::is_control) {
        bail!("--delivery tem mais de uma linha ou um caractere de controle ({length} caracteres recebidos); junte a frase numa linha; execute: {command}");
    }
    if length > MAX_DELIVERY {
        bail!("--delivery tem {length} caracteres (máximo: {MAX_DELIVERY}); encurte a frase; execute: {command}");
    }
    Ok(phrase.to_string())
}
