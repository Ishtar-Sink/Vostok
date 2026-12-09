//! Leitura da transcrição do Claude Code a partir de um deslocamento. Só números, IDs e o texto dos
//! comandos saem daqui, e o texto dos comandos vive só em memória: nada da conversa é guardado.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::commands::record_time::seconds_of;

/// Tamanho do horário sem fração nem fuso (`AAAA-MM-DDTHH:MM:SS`).
const TIMESTAMP_LEN: usize = 19;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
}

impl Usage {
    /// Contexto de entrada da chamada.
    pub fn context(&self) -> u64 {
        self.input + self.cache_read + self.cache_write
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub id: String,
    pub at: Option<i64>,
    pub usage: Usage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Call(Call),
    Command(String),
    Truncated,
}

#[derive(Debug, Default)]
pub struct Chunk {
    pub events: Vec<Event>,
    pub end: u64,
    pub restarted: bool,
}

/// Linhas completas de uma transcrição, sem a quebra, e onde a leitura parou.
#[derive(Debug, Default)]
pub struct RawChunk {
    pub lines: Vec<String>,
    pub end: u64,
    pub restarted: bool,
}

/// Lê as linhas completas depois de `offset`; um arquivo menor que o deslocamento é relido do início.
pub fn read_lines(path: &Path, offset: u64) -> Result<RawChunk> {
    let mut file =
        File::open(path).with_context(|| format!("transcrição {} não abriu", path.display()))?;
    let size = file.metadata()?.len();
    let restarted = size < offset;
    let start = if restarted { 0 } else { offset };
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let complete = bytes
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |at| at + 1);
    let text = String::from_utf8_lossy(&bytes[..complete]);
    Ok(RawChunk {
        lines: text.lines().map(str::to_string).collect(),
        end: start + complete as u64,
        restarted,
    })
}

/// Eventos das linhas completas depois de `offset`.
pub fn read_from(path: &Path, offset: u64) -> Result<Chunk> {
    let raw = read_lines(path, offset)?;
    Ok(Chunk {
        events: raw.lines.iter().flat_map(|line| parse_line(line)).collect(),
        end: raw.end,
        restarted: raw.restarted,
    })
}

/// Eventos de uma linha; linha inválida ou de tipo desconhecido não gera nada.
pub fn parse_line(line: &str) -> Vec<Event> {
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    match value.get("type").and_then(Value::as_str) {
        Some("assistant") => assistant_events(&value),
        Some("user") if is_truncated(&value) => vec![Event::Truncated],
        _ => Vec::new(),
    }
}

fn assistant_events(value: &Value) -> Vec<Event> {
    let message = &value["message"];
    let mut events = Vec::new();
    if let (Some(id), Some(usage)) = (message["id"].as_str(), message.get("usage")) {
        events.push(Event::Call(Call {
            id: id.to_string(),
            at: value["timestamp"].as_str().and_then(timestamp_seconds),
            usage: usage_of(usage),
        }));
    }
    let blocks = message["content"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    events.extend(blocks.iter().filter_map(bash_command).map(Event::Command));
    events
}

fn usage_of(usage: &Value) -> Usage {
    let count = |key: &str| usage[key].as_u64().unwrap_or(0);
    Usage {
        input: count("input_tokens"),
        cache_read: count("cache_read_input_tokens"),
        cache_write: count("cache_creation_input_tokens"),
        output: count("output_tokens"),
    }
}

fn bash_command(block: &Value) -> Option<String> {
    let is_bash =
        block["type"].as_str() == Some("tool_use") && block["name"].as_str() == Some("Bash");
    is_bash
        .then(|| block["input"]["command"].as_str().map(str::to_string))
        .flatten()
}

fn is_truncated(value: &Value) -> bool {
    value["toolUseResult"].get("persistedOutputPath").is_some()
}

/// Segundos UTC de um horário da transcrição, aceitando a fração de segundo.
pub fn timestamp_seconds(text: &str) -> Option<i64> {
    let head = text.get(..TIMESTAMP_LEN)?;
    seconds_of(&format!("{head}Z"))
}
