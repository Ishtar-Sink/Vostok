//! Estimativa de tokens pelos bytes das linhas novas da transcrição, nas ferramentas sem leitor de
//! transcrição (RF-04). Só os números saem daqui: o texto das linhas não é guardado.

use std::collections::BTreeMap;

use super::attribution::{self, Ids, ScopeState, Target};

/// Bytes por token na estimativa (RF-04).
pub const BYTES_PER_TOKEN: u64 = 4;

/// Bytes de cada linha, com a quebra, somados no escopo vigente antes de a linha mudá-lo. A chave
/// diz se o alvo é uma onda, para a repartição entre as tarefas dela.
pub fn estimate(
    lines: &[String],
    state: &mut ScopeState,
    ids: &Ids,
) -> BTreeMap<(bool, Target), u64> {
    let mut bytes = BTreeMap::new();
    for line in lines {
        *bytes.entry((state.is_wave(), state.target())).or_default() += line.len() as u64 + 1;
        attribution::observe(state, line, ids);
    }
    bytes
}

pub fn tokens(bytes: u64) -> u64 {
    bytes / BYTES_PER_TOKEN
}
