//! Cópia e remoção de arquivos da finalização.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::commands::finalize::strerror;

/// `mkdir -p`, com a mensagem do `mkdir` para o primeiro trecho do caminho que não pôde ser criado.
pub(crate) fn mkdir_p(path: &Path) -> std::result::Result<(), String> {
    let mut prefix = PathBuf::new();
    for component in path.components() {
        prefix.push(component);
        if prefix.is_dir() {
            continue;
        }
        let failure = if prefix.exists() {
            "Not a directory".to_string()
        } else {
            match fs::create_dir(&prefix) {
                Ok(()) => continue,
                Err(error) => strerror(&error),
            }
        };
        return Err(format!(
            "mkdir: cannot create directory ‘{}’: {failure}\n",
            prefix.display()
        ));
    }
    Ok(())
}

pub(crate) fn copy_file(source: &Path, target: &Path) -> std::result::Result<(), String> {
    fs::copy(source, target).map(|_| ()).map_err(|error| {
        format!(
            "cp: cannot copy '{}' to '{}': {}\n",
            source.display(),
            target.display(),
            strerror(&error)
        )
    })
}

/// Copia o conteúdo de uma pasta, inclusive arquivos ocultos e pastas vazias.
pub(crate) fn copy_dir(source: &Path, target: &Path) -> std::result::Result<(), String> {
    let error = |path: &Path, error: io::Error| {
        format!(
            "cp: cannot copy '{}': {}\n",
            path.display(),
            strerror(&error)
        )
    };
    fs::create_dir_all(target).map_err(|e| error(target, e))?;
    for entry in fs::read_dir(source).map_err(|e| error(source, e))? {
        let entry = entry.map_err(|e| error(source, e))?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &destination)?;
        } else {
            copy_file(&path, &destination)?;
        }
    }
    Ok(())
}

/// Remove um arquivo ou uma pasta inteira; não falha se o caminho não existir.
pub(crate) fn remove_path(path: &Path) -> Result<()> {
    let result = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => return Ok(()),
    };
    result.with_context(|| format!("não foi possível remover {}", path.display()))
}
