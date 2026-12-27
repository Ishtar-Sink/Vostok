//! Medida do contexto de uma sessão pelo fim da transcrição.

use std::fs;
use std::path::Path;

use crate::commands::metrics::transcript::{self, Event};

/// A última chamada fica no fim do arquivo; ler só o trecho mantém o hook rápido (RNF-04).
const TAIL_BYTES: u64 = 1024 * 1024;

/// Contexto de entrada da última chamada com consumo; `None` quando não dá para medir.
pub fn of_transcript(path: &Path) -> Option<u64> {
    if !path.is_file() {
        return None;
    }
    // Erro de leitura vira `None`: sem medida o aviso não aparece, e o hook não pode falhar (RNF-05).
    let size = fs::metadata(path).ok()?.len();
    let chunk = transcript::read_lines(path, size.saturating_sub(TAIL_BYTES)).ok()?;
    chunk.lines.iter().rev().find_map(|line| context_of(line))
}

/// A linha cortada no começo do trecho não é JSON válido e não gera evento.
fn context_of(line: &str) -> Option<u64> {
    transcript::parse_line(line)
        .into_iter()
        .find_map(|event| match event {
            Event::Call(call) => Some(call.usage.context()).filter(|&tokens| tokens > 0),
            _ => None,
        })
}
