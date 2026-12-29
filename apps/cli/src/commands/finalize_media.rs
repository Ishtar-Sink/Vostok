//! Mídia de uma evidência no documento final: embutida até o limite ou copiada para `assets/`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::finalize::{
    base64, html_escape, html_escape_bytes, media_type, mime_type, MediaType, ASSETS_DIR,
};
use crate::support::config_get;

/// Quantas evidências foram embutidas no documento e quantas foram para `assets/`.
#[derive(Default)]
pub(super) struct MediaCounts {
    pub embedded: usize,
    pub assets: usize,
}

/// Arquivo a mostrar e a pasta dele dentro de `assets/`.
pub(super) struct Piece<'p> {
    pub source: &'p Path,
    pub folder: &'p str,
    pub name: &'p str,
}

/// Para onde a mídia vai: a montagem do documento, a contagem e os erros.
pub(super) struct MediaOut<'o> {
    /// `documents.yml`.
    pub config: PathBuf,
    pub stage: &'o Path,
    pub counts: &'o mut MediaCounts,
    pub errors: &'o mut String,
}

/// HTML da mídia de uma evidência. Imagem e vídeo até o limite vão em base64 e texto, escapado num
/// bloco de código; o resto é copiado para `<montagem>/assets/<pasta>/` e citado por link.
pub(super) fn media_html(out: &mut MediaOut, piece: &Piece) -> Result<Vec<u8>> {
    let Piece {
        source,
        folder,
        name,
    } = piece;
    let kind = media_type(&out.config, name, out.errors);
    let size = fs::metadata(source).map(|meta| meta.len()).unwrap_or(0);
    let Some(reason) = outside_reason(out, kind, size) else {
        out.counts.embedded += 1;
        let bytes = fs::read(source)
            .with_context(|| format!("não foi possível ler {}", source.display()))?;
        return Ok(embedded_media(kind, name, &bytes));
    };
    out.counts.assets += 1;
    let target_dir = out.stage.join(ASSETS_DIR).join(folder);
    fs::create_dir_all(&target_dir)?;
    fs::copy(source, target_dir.join(name))
        .with_context(|| format!("não foi possível copiar {}", source.display()))?;
    let link = format!("{ASSETS_DIR}/{folder}/{name}");
    Ok(format!(
        "<p class=\"asset\"><a href=\"{}\">{}</a><small>{}, {reason}; abre ao lado do documento.</small></p>",
        html_escape(&url_path(&link)),
        html_escape(name),
        human_size(size)
    )
    .into_bytes())
}

/// Por que o arquivo não é embutido; `None` quando ele cabe no documento.
fn outside_reason(out: &mut MediaOut, kind: MediaType, size: u64) -> Option<String> {
    let limit_mb = config_get(&out.config, "embed_max_mb").unwrap_or_else(|error| {
        out.errors.push_str(&format!("{error}\n"));
        String::new()
    });
    let limit = (limit_mb.parse::<f64>().unwrap_or(0.0) * 1_048_576.0) as u64;
    if kind == MediaType::Other {
        return Some("tipo sem visualização no documento".to_string());
    }
    (size > limit).then(|| format!("acima do limite de {limit_mb} MB para embutir"))
}

fn embedded_media(kind: MediaType, name: &str, bytes: &[u8]) -> Vec<u8> {
    match kind {
        MediaType::Text => [
            b"<pre><code>".as_slice(),
            &html_escape_bytes(bytes),
            b"</code></pre>",
        ]
        .concat(),
        MediaType::Image => format!(
            "<img alt=\"{}\" src=\"data:{};base64,{}\">",
            html_escape(name),
            mime_type(name),
            base64(bytes)
        )
        .into_bytes(),
        MediaType::Video => format!(
            "<video controls preload=\"metadata\" src=\"data:{};base64,{}\"></video>",
            mime_type(name),
            base64(bytes)
        )
        .into_bytes(),
        MediaType::Other => Vec::new(),
    }
}

/// Tamanho legível: KB ou MB, com uma casa decimal.
fn human_size(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0)
    } else {
        format!("{:.1} KB", bytes / 1024.0)
    }
}

/// Caminho relativo seguro para um `href`: `%`, espaço, `#` e `?` codificados.
fn url_path(path: &str) -> String {
    path.replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23")
        .replace('?', "%3F")
}
