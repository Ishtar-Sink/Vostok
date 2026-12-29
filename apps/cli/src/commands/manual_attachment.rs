//! Anexo de um caso manual: o que é aceito, a gravação em duas fases e a remoção (SPEC-135, RF-07,
//! RN-03, CB-01 a CB-03).

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::manual_progress::{Attachment, Case, Listed, Origin, Progress, Stage};
use crate::safe_write::{stage_from, Received};
use crate::support::config_get;

/// Extensões aceitas: o painel mostra todas sem executar nada delas.
pub const ACCEPTED: [&str; 13] = [
    "png", "jpg", "jpeg", "gif", "webp", "mp4", "webm", "mov", "txt", "log", "md", "csv", "json",
];
const LIMIT_KEY: &str = "evidence_attachment_max_mb";
const DEFAULT_MAX_MB: u64 = 50;
const BYTES_PER_MB: u64 = 1_048_576;
const MAX_NAME_CHARS: usize = 100;
/// O sistema de arquivos limita o nome em bytes, e o número da frente também conta.
const MAX_NAME_BYTES: usize = 200;
/// Nome curto do temporário, para um nome longo de anexo não estourar o limite do sistema.
const INCOMING: &str = "envio";
const NOTHING: &str = "; nada foi gravado";

/// Anexo já inteiro no disco, à espera do nome final; descartado, não deixa arquivo.
pub struct Incoming {
    name: String,
    received: Received,
}

/// Limite de cada anexo, em bytes, do `tasks.yml` do projeto.
pub fn max_bytes(config: &Path) -> Result<u64> {
    let header = format!("{LIMIT_KEY}:");
    let text = fs::read_to_string(config)
        .with_context(|| format!("não foi possível ler {}", config.display()))?;
    if !text.lines().any(|line| line.starts_with(&header)) {
        return Ok(DEFAULT_MAX_MB * BYTES_PER_MB);
    }
    let value = config_get(config, LIMIT_KEY)?;
    value
        .parse::<u64>()
        .ok()
        .filter(|mb| *mb > 0)
        .and_then(|mb| mb.checked_mul(BYTES_PER_MB))
        .with_context(|| {
            format!("{LIMIT_KEY} inválido em config/tasks.yml: '{value}'; use um número inteiro de MB a partir de 1")
        })
}

/// Recebe o conteúdo sem a trava do caso, para um envio grande não parar as outras gravações.
pub fn receive(case: &Case, name: &str, reader: &mut dyn Read, limit: u64) -> Result<Incoming> {
    let name = valid_name(name)?;
    let folder = case.folder();
    fs::create_dir_all(&folder)
        .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    let received = stage_from(&folder.join(INCOMING), reader, limit)
        .with_context(|| format!("'{name}' não foi recebido por inteiro{NOTHING}"))?;
    let Some(received) = received else {
        bail!(
            "'{name}' passa do limite de {} MB por anexo ({LIMIT_KEY}){NOTHING}",
            limit / BYTES_PER_MB
        );
    };
    if received.size == 0 {
        bail!("'{name}' está vazio; anexe um arquivo com conteúdo{NOTHING}");
    }
    Ok(Incoming { name, received })
}

fn valid_name(given: &str) -> Result<String> {
    let name = given.rsplit(['/', '\\']).next().unwrap_or(given).trim();
    let too_long = name.chars().count() > MAX_NAME_CHARS || name.len() > MAX_NAME_BYTES;
    if name.is_empty()
        || name == "."
        || name == ".."
        || too_long
        || name.chars().any(char::is_control)
    {
        bail!(
            "nome de anexo inválido: '{}'; use um nome de até {MAX_NAME_CHARS} caracteres, sem quebra de linha{NOTHING}",
            name.escape_debug()
        );
    }
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    if !ACCEPTED
        .iter()
        .any(|accepted| accepted.eq_ignore_ascii_case(extension))
    {
        bail!(
            "tipo de anexo não aceito: '{name}'; use {}{NOTHING}",
            ACCEPTED.join(", ")
        );
    }
    Ok(name.to_string())
}

/// Dá o número e o nome final e acrescenta o anexo ao andamento; devolve também o aviso do que o
/// roteiro novo descartou.
pub fn store(
    case: &Case,
    incoming: Incoming,
    stage: Stage,
    origin: Origin,
) -> Result<(Attachment, Option<&'static str>)> {
    let Incoming { name, received } = incoming;
    let folder = case.stage_folder(stage);
    let mut attachment = Attachment {
        stage,
        file: String::new(),
        origin,
        sha256: received.sha256,
    };
    let mut written: Option<PathBuf> = None;
    let result = case.update(|progress| {
        fs::create_dir_all(&folder)
            .with_context(|| format!("não foi possível criar {}", folder.display()))?;
        attachment.file = format!("{:02}-{name}", next_number(progress, stage, &folder)?);
        let dest = folder.join(&attachment.file);
        received
            .staged
            .commit_as(&dest)
            .with_context(|| format!("não foi possível gravar {}", dest.display()))?;
        written = Some(dest);
        progress.attachments.push(attachment.clone());
        Ok(())
    });
    match result {
        Ok(loaded) => Ok((attachment, loaded.discarded)),
        Err(error) => {
            if let Some(path) = written {
                // O erro a relatar é o do andamento; sem a linha dele, o arquivo não é anexo.
                let _ = fs::remove_file(path);
            }
            Err(error)
        }
    }
}

/// Conta também a pasta, para o arquivo que saiu da lista não ser trocado por outro.
fn next_number(progress: &Progress, stage: Stage, folder: &Path) -> Result<u64> {
    let listed = progress
        .attachments
        .iter()
        .filter(|attachment| attachment.stage == stage)
        .map(|attachment| attachment.file.clone());
    let mut names: Vec<String> = listed.collect();
    for entry in fs::read_dir(folder)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    let numbers = names
        .iter()
        .filter_map(|name| name.split_once('-')?.0.parse::<u64>().ok());
    Ok(numbers.max().unwrap_or(0).saturating_add(1))
}

/// Tira o anexo da lista e só depois apaga o arquivo; o agente não remove o que é do usuário.
pub fn remove(case: &Case, stage: Stage, file: &str, by: Origin) -> Result<Option<&'static str>> {
    let mut path = PathBuf::new();
    let loaded = case.update(|progress| {
        let target = removable(case, progress, (stage, file), by)?;
        if !target.legacy {
            progress
                .attachments
                .retain(|item| item.stage != stage || item.file != file);
        }
        path = target.path;
        Ok(())
    })?;
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("não foi possível apagar {}", path.display()))
        }
        _ => Ok(loaded.discarded),
    }
}

/// Anexo a remover, primeiro na lista e depois no caminho antigo, se `by` pode removê-lo.
fn removable(
    case: &Case,
    progress: &Progress,
    (stage, file): (Stage, &str),
    by: Origin,
) -> Result<Listed> {
    let target = case
        .attachments(progress)
        .into_iter()
        .filter(|item| item.attachment.stage == stage && item.attachment.file == file)
        .min_by_key(|item| item.legacy);
    let Some(target) = target else {
        bail!("'{file}' não é anexo deste caso{NOTHING}");
    };
    if by == Origin::Agent && target.attachment.origin == Origin::User {
        bail!("'{file}' é anexo do usuário; só ele pode removê-lo{NOTHING}");
    }
    Ok(target)
}
