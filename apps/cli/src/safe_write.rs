//! Gravação segura: temporário na pasta do destino, disco sincronizado e só então a troca.

use std::fs::{self, DirEntry, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

const MAX_LINK_HOPS: usize = 40;
const STALE_AFTER: Duration = Duration::from_secs(3600);
const COPY_BUFFER: usize = 64 * 1024;
const TEMP_SUFFIX: &str = ".tmp";
const TOO_MANY_LINKS: &str = "links simbólicos demais; aponte o link para um arquivo";
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Conteúdo pronto num temporário, à espera da troca pelo destino.
pub(crate) struct Staged {
    pub(crate) temp: PathBuf,
    pub(crate) dest: PathBuf,
}

impl Staged {
    /// Troca para um nome escolhido só no fim, na mesma pasta ou noutra do mesmo disco.
    pub(crate) fn commit_as(self, dest: &Path) -> io::Result<()> {
        fs::rename(&self.temp, dest)
    }
}

/// Conteúdo recebido em partes, com o tamanho e a impressão dele.
pub(crate) struct Received {
    pub(crate) staged: Staged,
    pub(crate) sha256: String,
    pub(crate) size: u64,
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Depois da troca o temporário não existe mais.
        let _ = fs::remove_file(&self.temp);
    }
}

/// Grava o arquivo inteiro ou o deixa como estava.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    write_with(path, content.as_ref(), |from, to| fs::rename(from, to))
}

/// Grava só quando o conteúdo muda, para não esperar o disco à toa.
pub(crate) fn write_if_changed(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    let content = content.as_ref();
    if fs::read(path).is_ok_and(|current| current == content) {
        return Ok(());
    }
    write(path, content)
}

/// Apaga de `dir` os arquivos de `names`, menos o `keep`, que só a troca pode substituir.
pub(crate) fn remove_all_but(dir: &Path, names: &[String], keep: &str) -> io::Result<()> {
    names
        .iter()
        .filter(|name| *name != keep)
        .try_for_each(|name| fs::remove_file(dir.join(name)))
}

pub(crate) fn stage(path: &Path, content: &[u8]) -> io::Result<Staged> {
    let (dest, permissions) = writable_destination(path)?;
    remove_stale_temps(&dest);
    let (temp, file) = create_temp(&dest, &SEQUENCE)?;
    let staged = Staged { temp, dest };
    fill(file, content, permissions)?;
    Ok(staged)
}

/// Recebe o conteúdo em partes, sem o guardar na memória; `None` quando ele passa de `limit` bytes.
pub(crate) fn stage_from(
    path: &Path,
    reader: &mut dyn Read,
    limit: u64,
) -> io::Result<Option<Received>> {
    let (dest, permissions) = writable_destination(path)?;
    remove_stale_temps(&dest);
    let (temp, mut file) = create_temp(&dest, &SEQUENCE)?;
    let staged = Staged { temp, dest };
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    let (size, sha256) = copy_hashed(&mut reader.take(limit.saturating_add(1)), &mut file)?;
    if size > limit {
        return Ok(None);
    }
    file.sync_all()?;
    Ok(Some(Received {
        staged,
        sha256,
        size,
    }))
}

/// Copia em partes e devolve o tamanho e o SHA-256 do que passou.
pub(crate) fn copy_hashed(
    reader: &mut dyn Read,
    writer: &mut dyn Write,
) -> io::Result<(u64, String)> {
    let mut buffer = vec![0; COPY_BUFFER];
    let mut hasher = Sha256::new();
    let mut size = 0;
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        writer.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        size += count as u64;
    }
    let digest = hasher.finalize();
    Ok((
        size,
        digest.iter().map(|byte| format!("{byte:02x}")).collect(),
    ))
}

/// Temporário de nome fixo, para quem grava sob trava e precisa reconhecer a sobra.
pub(crate) fn stage_suffixed(path: &Path, suffix: &str, content: &[u8]) -> io::Result<Staged> {
    let (dest, permissions) = writable_destination(path)?;
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    let temp = dest.with_file_name(name);
    let file = File::create(&temp)?;
    let staged = Staged { temp, dest };
    fill(file, content, permissions)?;
    Ok(staged)
}

fn write_with(
    path: &Path,
    content: &[u8],
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<()> {
    replace(path, content, rename)
        .with_context(|| format!("não foi possível gravar {}", path.display()))
}

/// Sem `Staged`: a parada no meio da troca deixa a sobra, como a queda do processo deixaria.
fn replace(
    path: &Path,
    content: &[u8],
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let (dest, permissions) = writable_destination(path)?;
    remove_stale_temps(&dest);
    let (temp, file) = create_temp(&dest, &SEQUENCE)?;
    fill(file, content, permissions)
        .and_then(|()| rename(&temp, &dest))
        .inspect_err(|_| {
            // O erro a relatar é o da gravação; a sobra que não sair agora sai numa próxima.
            let _ = fs::remove_file(&temp);
        })
}

fn writable_destination(path: &Path) -> io::Result<(PathBuf, Option<Permissions>)> {
    let dest = destination(path)?;
    let permissions = existing_permissions(&dest)?;
    Ok((dest, permissions))
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Segue os links à mão porque `canonicalize` falha no link para um arquivo que ainda não existe.
fn destination(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..=MAX_LINK_HOPS {
        let Ok(target) = fs::read_link(&current) else {
            return Ok(current);
        };
        current = folder_of(&current).join(target);
    }
    Err(io::Error::other(TOO_MANY_LINKS))
}

/// Abrir para escrita recusa o mesmo que o `fs::write` recusava, inclusive por dono e ACL.
fn existing_permissions(dest: &Path) -> io::Result<Option<Permissions>> {
    match OpenOptions::new().write(true).open(dest) {
        Ok(file) => Ok(Some(file.metadata()?.permissions())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn remove_stale_temps(dest: &Path) {
    let name = dest.file_name().and_then(|name| name.to_str());
    let (Some(name), Ok(entries)) = (name, fs::read_dir(folder_of(dest))) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().and_then(temp_base) == Some(name) && is_stale(&entry) {
            // Uma sobra que não sai não impede a gravação.
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn is_stale(entry: &DirEntry) -> bool {
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    matches!(modified.map(|time| time.elapsed()), Ok(Ok(age)) if age > STALE_AFTER)
}

fn create_temp(dest: &Path, sequence: &AtomicU64) -> io::Result<(PathBuf, File)> {
    let Some(name) = dest.file_name() else {
        return Err(io::Error::other("o caminho não aponta para um arquivo"));
    };
    loop {
        let mut temp_name = std::ffi::OsString::from(".");
        temp_name.push(name);
        let seq = sequence.fetch_add(1, Ordering::Relaxed);
        temp_name.push(format!(".{}-{seq}{TEMP_SUFFIX}", std::process::id()));
        let temp = dest.with_file_name(temp_name);
        let opened = OpenOptions::new().write(true).create_new(true).open(&temp);
        if !matches!(&opened, Err(error) if error.kind() == io::ErrorKind::AlreadyExists) {
            return opened.map(|file| (temp, file));
        }
    }
}

fn fill(mut file: File, content: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(content)?;
    file.sync_all()
}

fn temp_base(name: &str) -> Option<&str> {
    let inner = name.strip_prefix('.')?.strip_suffix(TEMP_SUFFIX)?;
    let (base, id) = inner.rsplit_once('.')?;
    let (pid, seq) = id.split_once('-')?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (!base.is_empty() && digits(pid) && digits(seq)).then_some(base)
}

/// Diz se o nome é o de um temporário desta gravação, para as listagens o ignorarem.
pub fn is_temp_name(name: &str) -> bool {
    temp_base(name).is_some()
}

pub fn is_temp_path(path: &str) -> bool {
    is_temp_name(path.rsplit('/').next().unwrap_or(path))
}

pub fn is_not_temp(entry: &DirEntry) -> bool {
    !entry.file_name().to_str().is_some_and(is_temp_name)
}

#[cfg(all(test, unix))]
#[path = "safe_write_tests.rs"]
mod tests;
