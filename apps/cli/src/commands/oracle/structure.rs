//! Acompanhante `<nome>.estrutura.yml` do print: o que ele comprova, o que vai e volta do índice de
//! reaproveitamento e o que é guardado junto das evidências (SPEC-110).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};

use super::definition::{self, Oracle};
use super::verdict::Judged;
use super::{judge_search, read_optional, NOT_PROVEN};
use crate::commands::task::EvidenceEntry;
use crate::evidence_reuse::ReuseIndex;

/// Linhas que abrem os blocos do acompanhante; não são texto da tela.
const KEY_LINES: [&str; 2] = ["arvore: |", "texto: |"];

pub(super) fn judge(dir: &Path, entry: &EvidenceEntry, companion: Option<&[u8]>) -> Result<Judged> {
    let name = definition::companion_name(&entry.name);
    let Some(companion) = companion else {
        return Ok(refused(format!(
            "não há o acompanhante {name}; o comando do print grava `arvore` e `texto` nele."
        )));
    };
    let screen = without_keys(&String::from_utf8_lossy(companion));
    if screen.trim().is_empty() {
        return Ok(refused(format!("o acompanhante {name} está vazio.")));
    }
    if modified(&dir.join(&name))? < modified(&dir.join(&entry.name))? {
        return Ok(refused(format!(
            "o acompanhante {name} é mais antigo que a imagem; gere o print de novo. O comando do print grava o acompanhante depois da imagem."
        )));
    }
    Ok(judge_search(entry, &screen))
}

fn refused(problem: String) -> Judged {
    Judged::refused(format!("{problem} {NOT_PROVEN}"))
}

/// As chaves ficam em branco para o número das linhas continuar o do arquivo.
fn without_keys(companion: &str) -> String {
    companion
        .split('\n')
        .map(|line| {
            if KEY_LINES.contains(&line.trim_end()) {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn modified(path: &Path) -> Result<SystemTime> {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .with_context(|| format!("não foi possível ler a data de {}", path.display()))
}

fn beside(image: &Path) -> PathBuf {
    let dir = image.parent().unwrap_or(Path::new(""));
    let name = image.file_name().unwrap_or_default().to_string_lossy();
    definition::companion_of(dir, &name)
}

/// Apaga o acompanhante antes da captura, para o de uma tela anterior não valer pela nova.
pub(crate) fn clear(image: &Path) -> Result<()> {
    let path = beside(image);
    match fs::remove_file(&path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("não foi possível apagar {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Repõe o acompanhante da imagem copiada do índice; `false` quando a evidência depende dele e o
/// índice não o tem, e o print precisa ser gerado de novo.
pub(crate) fn restore(
    index: &ReuseIndex,
    key: &str,
    entry: Option<&EvidenceEntry>,
    image: &Path,
) -> Result<bool> {
    clear(image)?;
    let Some(companion) = index.companion(key) else {
        let declared = entry.and_then(|entry| entry.fields.get(definition::ORACLE_FIELD));
        if declared.is_some_and(|value| value.trim() == Oracle::Estrutura.name()) {
            return Ok(false);
        }
        let name = image.file_name().unwrap_or_default().to_string_lossy();
        eprintln!("Aviso: {name} reaproveitada sem o acompanhante no índice; a conferência segue para a pessoa.");
        return Ok(true);
    };
    let path = beside(image);
    fs::write(&path, companion)
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    Ok(true)
}

/// Guarda no índice o acompanhante que a captura acabou de gravar; `false` só avisa, e o print não
/// deve ser indexado sem ele.
pub(crate) fn remember(index: &ReuseIndex, key: &str, image: &Path) -> bool {
    let stored = read_optional(&beside(image))
        .and_then(|companion| index.store_companion(key, companion.as_deref()));
    let Err(error) = stored else {
        return true;
    };
    let name = image.file_name().unwrap_or_default().to_string_lossy();
    eprintln!(
        "Aviso: o acompanhante de {name} não foi para o índice de reaproveitamento: {error:#}"
    );
    false
}

/// Acompanhantes das evidências de imagem que existem na pasta, para serem guardados com elas.
pub(crate) fn companions(dir: &Path, evidences: &[EvidenceEntry]) -> Vec<String> {
    let mut names: Vec<String> = evidences
        .iter()
        .filter(|evidence| !definition::is_searchable_file(&evidence.name))
        .map(|evidence| definition::companion_name(&evidence.name))
        .filter(|name| dir.join(name).is_file())
        .collect();
    names.sort();
    names.dedup();
    names
}
