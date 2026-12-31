//! Execução da prova da subtarefa, com a saída em memória até o fim (SPEC-116, RF-04, RF-08).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::store::output_dir;
use crate::commands::task::shell_output;
use crate::support::sha256_hex;

/// O bash da verificação da tarefa, sem o `trap` dela, que repetiria o comando na saída.
const PRELUDE: &str = "set -eo pipefail\n";
const HASH_LENGTH: usize = 8;

/// Saída aceita de antes e de depois do código, e a da última recusa.
pub(super) const BEFORE: &str = "before.out";
pub(super) const AFTER: &str = "after.out";
pub(super) const REFUSED: &str = "refused.out";

/// O que a prova devolveu: o código de saída e a saída padrão com a de erro.
pub(super) struct Ran {
    pub(super) code: i32,
    pub(super) output: String,
}

pub(super) fn execute(root: &Path, command: &str) -> Result<Ran> {
    let (code, output) = shell_output(&format!("{PRELUDE}{command}"), root)?;
    Ok(Ran {
        code,
        output: String::from_utf8_lossy(&output).into_owned(),
    })
}

pub(super) fn missing_files(root: &Path, files: &[String]) -> Vec<String> {
    let missing = files.iter().filter(|file| !root.join(file).is_file());
    missing.cloned().collect()
}

/// Resumo dos arquivos do teste, igual em qualquer ordem da lista.
pub(super) fn digest(root: &Path, files: &[String]) -> Result<String> {
    let mut sorted: Vec<&String> = files.iter().collect();
    sorted.sort();
    let mut content = Vec::new();
    for file in sorted {
        let path = root.join(file);
        let bytes =
            fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))?;
        content.extend_from_slice(format!("{file}\0{}\0", bytes.len()).as_bytes());
        content.extend(bytes);
    }
    let mut hash = sha256_hex(&content);
    hash.truncate(HASH_LENGTH);
    Ok(hash)
}

pub(super) fn save_output(
    task: &Path,
    definition: &str,
    name: &str,
    output: &str,
) -> Result<PathBuf> {
    let folder = output_dir(task, definition);
    fs::create_dir_all(&folder)
        .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    let path = folder.join(name);
    crate::safe_write::write(&path, output)?;
    Ok(path)
}
