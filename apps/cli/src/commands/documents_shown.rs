//! O que o `documents brand --preview` mostra, a versão dele e a gravação só com a versão atual.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::commands::documents::{group_values, lookup, BrandArgs};
use crate::commands::shown_version::{print_version, require, version_of};
use crate::commands::task::shell_quoted;
use crate::harness::Harness;

const ICON_EXTENSIONS: [&str; 3] = ["svg", "png", "webp"];
const ICON_MAX_BYTES: u64 = 256 * 1024;
/// Marca de ícone sem conteúdo no lugar do tamanho: não se confunde com um arquivo vazio.
const ABSENT_PART: u64 = u64::MAX;

/// Identidade calculada e ainda não gravada.
pub(crate) struct Brand {
    pub path: PathBuf,
    /// `documents.yml` atual.
    pub content: String,
    /// `documents.yml` como ficaria.
    pub next: String,
    /// Avisos de contraste e cores que mudam.
    pub report: Vec<String>,
}

/// Mostra, com `--preview`, ou grava. Só o `--reset` grava sem versão: a identidade padrão é fixa.
pub(crate) fn deliver(args: &BrandArgs, harness: &Harness, brand: &Brand) -> Result<()> {
    if args.preview {
        return preview(harness, brand);
    }
    if !args.reset {
        let current = version_of(&shown_content(harness, brand)?);
        require(&current, args.version.as_deref(), &show_command(args))?;
    }
    fs::write(&brand.path, &brand.next)
        .with_context(|| format!("não foi possível gravar {}", brand.path.display()))?;
    print_report(brand);
    println!("Identidade gravada em vostok/config/documents.yml");
    Ok(())
}

pub(crate) fn validate_icon(harness: &Harness, icon: &str) -> Result<()> {
    let extension = Path::new(icon)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !ICON_EXTENSIONS.contains(&extension.as_str()) {
        bail!("--icon: '{icon}' precisa ser .svg, .png ou .webp");
    }
    let metadata = fs::metadata(project_root(harness).join(icon))
        .ok()
        .filter(|metadata| metadata.is_file())
        .ok_or_else(|| anyhow!("--icon: '{icon}' não existe a partir da raiz do projeto"))?;
    if metadata.len() > ICON_MAX_BYTES {
        bail!("--icon: '{icon}' passa de 256 KB");
    }
    Ok(())
}

fn project_root(harness: &Harness) -> &Path {
    harness.root.parent().unwrap_or(&harness.root)
}

fn print_report(brand: &Brand) {
    for line in &brand.report {
        println!("{line}");
    }
}

fn preview(harness: &Harness, brand: &Brand) -> Result<()> {
    let shown = shown_content(harness, brand)?;
    print_report(brand);
    if brand.report.is_empty() {
        println!("Nenhuma cor muda.");
    }
    for line in identity_lines(&brand.next) {
        println!("{line}");
    }
    print_version(&shown);
    Ok(())
}

fn identity_lines(content: &str) -> [String; 4] {
    let values = group_values(content, "brand");
    let value = |key| lookup(&values, key).filter(|value| !value.is_empty());
    let secondary_fallback = match value("primary") {
        Some(_) => "derivada da principal",
        None => "a do harness",
    };
    [
        ("Cor principal", "primary", "a do harness"),
        ("Cor secundária", "secondary", secondary_fallback),
        ("Nome", "name", "o do harness"),
        ("Ícone", "icon", "o do harness"),
    ]
    .map(|(label, key, fallback)| format!("{label}: {}", value(key).unwrap_or(fallback)))
}

/// O `documents.yml` atual, o que ficaria (cores, nome e caminho do ícone) e o conteúdo do ícone,
/// cada parte com o tamanho na frente.
fn shown_content(harness: &Harness, brand: &Brand) -> Result<Vec<u8>> {
    let icon = icon_bytes(harness, &brand.next)?;
    let parts = [
        Some(brand.content.as_bytes()),
        Some(brand.next.as_bytes()),
        icon.as_deref(),
    ];
    let mut shown = Vec::new();
    for part in parts {
        let size = part.map_or(ABSENT_PART, |bytes| bytes.len() as u64);
        shown.extend_from_slice(&size.to_le_bytes());
        shown.extend_from_slice(part.unwrap_or_default());
    }
    Ok(shown)
}

/// Conteúdo do ícone que ficaria gravado; `None` sem ícone ou com o arquivo ausente.
fn icon_bytes(harness: &Harness, content: &str) -> Result<Option<Vec<u8>>> {
    let values = group_values(content, "brand");
    let Some(icon) = lookup(&values, "icon").filter(|icon| !icon.is_empty()) else {
        return Ok(None);
    };
    match fs::read(project_root(harness).join(icon)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| {
            format!("não foi possível ler o ícone '{icon}'; informe outro com --icon")
        }),
    }
}

/// Comando da prévia com as mesmas opções da chamada recusada.
fn show_command(args: &BrandArgs) -> String {
    let options = [
        ("--primary", &args.primary),
        ("--secondary", &args.secondary),
        ("--name", &args.name),
        ("--icon", &args.icon),
    ];
    let mut command = "vostok documents brand --preview".to_string();
    for (flag, value) in options {
        if let Some(value) = value {
            command.push_str(&format!(" {flag} {}", shell_quoted(value)));
        }
    }
    command
}
