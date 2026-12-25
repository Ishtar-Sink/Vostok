//! O que o `rules preview` mostra e a versão que o `rules write` exige.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use super::rules::{write, RULES_DIR};
use super::shown_version::{print_version, require, version_of};

pub(super) fn preview(category: &str, input: &Path, target: &Path, built: &str) -> Result<()> {
    match fs::read(target) {
        Err(_) => {
            println!("Categoria nova: {RULES_DIR}/{category}.md");
            print!("{built}");
        }
        Ok(current) if current == built.as_bytes() => println!("Nenhuma mudança."),
        Ok(_) => print!("{}", unified_diff(target, built)?),
    }
    print_version(&shown_content(category, input, target)?);
    Ok(())
}

/// Recusa antes de qualquer gravação quando `version` não é a do `preview` de agora.
pub(super) fn require_shown(
    category: &str,
    input: &Path,
    target: &Path,
    version: Option<&str>,
) -> Result<()> {
    let current = version_of(&shown_content(category, input, target)?);
    let show_command = format!("vostok rules preview {category} {}", input.display());
    require(&current, version, &show_command)
}

/// Nome da categoria, arquivo recebido e arquivo atual, cada um com o tamanho na frente para
/// conteúdos diferentes não se confundirem; `-` marca a categoria que ainda não existe.
fn shown_content(category: &str, input: &Path, target: &Path) -> Result<Vec<u8>> {
    let received =
        fs::read(input).with_context(|| format!("não foi possível ler {}", input.display()))?;
    let current = fs::read(target).ok();
    let mut content = Vec::new();
    for part in [
        Some(category.as_bytes()),
        Some(received.as_slice()),
        current.as_deref(),
    ] {
        match part {
            Some(bytes) => {
                content.extend_from_slice(format!("{}\n", bytes.len()).as_bytes());
                content.extend_from_slice(bytes);
            }
            None => content.extend_from_slice(b"-\n"),
        }
    }
    Ok(content)
}

/// Diferença unificada (`diff -u`) entre a categoria atual e a nova, pelo `diff` do sistema.
fn unified_diff(current: &Path, built: &str) -> Result<String> {
    let temp = std::env::temp_dir().join(format!("tmp.{}", unique_suffix()));
    write(&temp, built)?;
    let output = Command::new("diff")
        .arg("-u")
        .arg(current)
        .arg(&temp)
        .output();
    let _ = fs::remove_file(&temp);
    let output = output.context("não foi possível executar o diff")?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    format!("{}{nanos}", std::process::id())
}
