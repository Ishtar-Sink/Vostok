//! Trava de uma chamada do `vostok conduct run` por projeto (SPEC-112, RF-14 e CB-09).

use std::fs::{self, File, OpenOptions, TryLockError};

use anyhow::{bail, Context, Result};

use crate::harness::Harness;

const LOCK_DIR: &str = "autonomy";
const LOCK_FILE: &str = "conduct-run.lock";
const BUSY: &str = "outro vostok conduct run está em andamento neste projeto";

/// Trava do sistema sobre o arquivo, solta quando o processo acaba. O arquivo sobrar não significa
/// nada: só a trava conta, por isso ele nunca é apagado.
#[derive(Debug)]
pub(super) struct RunLock(File);

impl RunLock {
    pub(super) fn acquire(harness: &Harness) -> Result<RunLock> {
        let dir = harness.path("state")?.join(LOCK_DIR);
        fs::create_dir_all(&dir)
            .with_context(|| format!("não foi possível criar {}", dir.display()))?;
        let path = dir.join(LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("não foi possível abrir {}", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(RunLock(file)),
            Err(TryLockError::WouldBlock) => bail!("{BUSY}"),
            Err(TryLockError::Error(error)) => {
                bail!("não foi possível travar {}: {error}", path.display())
            }
        }
    }
}

impl Drop for RunLock {
    fn drop(&mut self) {
        // Fechar o arquivo já solta a trava; uma falha aqui não muda isso.
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn installed() -> (TempDir, Harness) {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("vostok");
        crate::embedded::extract_to(&root).unwrap();
        (dir, Harness { root })
    }

    #[test]
    fn lock_refuses_a_second_holder() {
        let (_dir, harness) = installed();
        let _held = RunLock::acquire(&harness).unwrap();
        let error = RunLock::acquire(&harness).unwrap_err();
        assert_eq!(error.to_string(), BUSY);
    }

    #[test]
    fn lock_is_free_after_drop() {
        let (_dir, harness) = installed();
        let held = RunLock::acquire(&harness).unwrap();
        assert!(RunLock::acquire(&harness).is_err());
        drop(held);
        assert!(RunLock::acquire(&harness).is_ok());
    }

    #[test]
    fn leftover_file_does_not_block() {
        let (_dir, harness) = installed();
        let path = harness.path("state").unwrap().join("autonomy");
        fs::create_dir_all(&path).unwrap();
        let path = path.join("conduct-run.lock");
        fs::write(&path, "sobra").unwrap();
        let held = RunLock::acquire(&harness).unwrap();
        drop(held);
        assert_eq!(fs::read_to_string(&path).unwrap(), "sobra");
    }
}
