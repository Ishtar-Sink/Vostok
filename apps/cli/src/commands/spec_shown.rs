//! Versão da spec refinada mostrada ao usuário: o corpo depois do front-matter, o mesmo conteúdo
//! do `content_hash`, para que mudar só o front-matter (status, datas, aval) não mude a versão.

use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::commands::shown_version::{print_version, require, version_of};
use crate::support::sha256_hex;

/// SHA-256 do conteúdo depois do front-matter, sem `\r` no fim das linhas.
pub(crate) fn content_hash(file: &Path) -> Result<String> {
    Ok(sha256_hex(body_of(file)?.as_bytes()))
}

pub(crate) fn front_matter_body(content: &str) -> String {
    let mut inside = false;
    let mut body = String::new();
    for (index, raw) in content.split_terminator('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            inside = false;
        } else if !inside {
            body.push_str(line);
            body.push('\n');
        }
    }
    body
}

/// Imprime a versão atual da refinada, como última linha dos comandos que a mostram.
pub(crate) fn print_spec_version(file: &Path) -> Result<()> {
    print_version(body_of(file)?.as_bytes());
    Ok(())
}

/// Recusa a aprovação, antes de qualquer gravação, quando `given` não é a versão atual da refinada.
pub(crate) fn require_spec_version(spec_id: &str, file: &Path, given: Option<&str>) -> Result<()> {
    let current = version_of(body_of(file)?.as_bytes());
    let show_command = format!("vostok spec approve validate {spec_id}");
    require(&current, given, &show_command)
}

fn body_of(file: &Path) -> Result<String> {
    Ok(front_matter_body(&fs::read_to_string(file)?))
}
