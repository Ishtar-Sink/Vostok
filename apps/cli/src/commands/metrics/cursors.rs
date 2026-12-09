//! Cursores da coleta (até onde cada transcrição já foi lida) e a trava por arquivo, em
//! `<paths.state>/metrics/`, fora do git.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{bail, Context, Result};

use crate::harness::Harness;
use crate::support::{yaml_escape, yaml_unescape};

/// Quantos IDs de mensagem recentes cada cursor guarda para não contar de novo uma transcrição relida.
pub const RECENT_IDS_WINDOW: usize = 200;
/// Uma trava mais velha que isso foi esquecida por uma coleta interrompida.
const STALE_LOCK: Duration = Duration::from_secs(60);
const LOCK_RETRY: Duration = Duration::from_millis(50);
const LOCK_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cursor {
    pub offset: u64,
    pub last_at: Option<i64>,
    pub scope: Vec<(String, String)>,
    pub recent_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cursors {
    pub entries: BTreeMap<String, Cursor>,
}

impl Cursors {
    /// Cursores gravados; arquivo ausente ou ilegível começa vazio.
    pub fn load(path: &Path) -> Cursors {
        let text = fs::read_to_string(path).unwrap_or_default();
        let mut entries = BTreeMap::new();
        let mut current: Option<(String, Cursor)> = None;
        for line in text.lines() {
            if let Some(key) = entry_key(line) {
                entries.extend(current.take());
                current = Some((key, Cursor::default()));
            } else if let Some((_, cursor)) = current.as_mut() {
                read_field(cursor, line.trim());
            }
        }
        entries.extend(current);
        Cursors { entries }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut text = String::new();
        for (key, cursor) in &self.entries {
            text.push_str(&render_entry(key, cursor));
        }
        let dir = path.parent().context("cursores sem pasta")?;
        fs::create_dir_all(dir)
            .with_context(|| format!("pasta {} não foi criada", dir.display()))?;
        let temporary = path.with_extension("yml.tmp");
        fs::write(&temporary, text)
            .with_context(|| format!("{} não foi gravado", temporary.display()))?;
        fs::rename(&temporary, path)
            .with_context(|| format!("{} não foi gravado", path.display()))?;
        Ok(())
    }
}

fn entry_key(line: &str) -> Option<String> {
    let key = line.strip_prefix('"')?.strip_suffix("\":")?;
    Some(yaml_unescape(key))
}

fn read_field(cursor: &mut Cursor, line: &str) {
    let Some((key, value)) = line.split_once(':') else {
        return;
    };
    let value = value.trim();
    match key {
        "offset" => cursor.offset = value.parse().unwrap_or(0),
        "last_at" => cursor.last_at = value.parse().ok(),
        "scope" => cursor.scope = inline_map(value),
        "recent_ids" => cursor.recent_ids = inline_list(value),
        _ => {}
    }
}

fn inner(value: &str, open: char, close: char) -> &str {
    value
        .strip_prefix(open)
        .and_then(|rest| rest.strip_suffix(close))
        .unwrap_or("")
}

/// Itens de uma lista em linha (`[a, b]`).
pub fn inline_list(value: &str) -> Vec<String> {
    inner(value, '[', ']')
        .split(',')
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Pares de um mapa em linha (`{ a: 1, b: 2 }`).
pub fn inline_map(value: &str) -> Vec<(String, String)> {
    inner(value, '{', '}')
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect()
}

fn render_entry(key: &str, cursor: &Cursor) -> String {
    let mut text = format!("\"{}\":\n  offset: {}\n", yaml_escape(key), cursor.offset);
    if let Some(at) = cursor.last_at {
        text.push_str(&format!("  last_at: {at}\n"));
    }
    let scope: Vec<String> = cursor
        .scope
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
    let scope = if scope.is_empty() {
        "{}".to_string()
    } else {
        format!("{{ {} }}", scope.join(", "))
    };
    text.push_str(&format!("  scope: {scope}\n"));
    text.push_str(&format!(
        "  recent_ids: [{}]\n",
        cursor.recent_ids.join(", ")
    ));
    text
}

fn metrics_state(harness: &Harness) -> PathBuf {
    harness
        .path("state")
        .unwrap_or_else(|_| harness.root.join(".state"))
        .join("metrics")
}

pub fn cursors_path(harness: &Harness) -> PathBuf {
    metrics_state(harness).join("cursors.yml")
}

pub fn locks_dir(harness: &Harness) -> PathBuf {
    metrics_state(harness).join("locks")
}

/// Trava de um arquivo: existe enquanto a coleta que a criou grava; removida ao sair do escopo.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
}

impl Lock {
    pub fn acquire(dir: &Path, name: &str) -> Result<Lock> {
        fs::create_dir_all(dir)
            .with_context(|| format!("pasta das travas {} não foi criada", dir.display()))?;
        let path = dir.join(format!("{name}.lock"));
        let started = Instant::now();
        loop {
            if OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .is_ok()
            {
                return Ok(Lock { path });
            }
            if is_stale(&path) {
                let _ = fs::remove_file(&path);
                continue;
            }
            if started.elapsed() >= LOCK_TIMEOUT {
                bail!("trava {name} ocupada por outra coleta; nada foi gravado");
            }
            thread::sleep(LOCK_RETRY);
        }
    }
}

fn is_stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > STALE_LOCK)
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
