//! Teto comum de saída: o comando roda num processo filho com a saída capturada; acima do teto, o
//! pai grava a saída inteira em `<state>/saidas/` e imprime só o começo, com a linha que diz onde
//! continuar a leitura.

use std::fs::{self, File};
use std::io::{self, IsTerminal, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use anyhow::Result;
use clap::CommandFactory;

use crate::harness::Harness;

/// O Claude Code guarda em arquivo a saída perto de 30.000 bytes e mostra só 2 KB; a folga cobre os
/// acentos, que ocupam dois bytes.
pub const OUTPUT_LIMIT: usize = 28_000;
const CHILD_ENV: &str = "VOSTOK_OUTPUT_CHILD";
const OUTPUT_DIR: &str = "saidas";
const MAX_FILES: usize = 20;
const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const HASH_HEX: usize = 8;

/// Roda o comando atual sob o teto. Devolve `Ok(())` quando o comando deve seguir neste processo.
pub fn guard(exempt: bool) -> Result<()> {
    if exempt {
        return Ok(());
    }
    if std::env::var_os(CHILD_ENV).is_some() {
        // Tirada antes de qualquer processo filho, para os comandos que este chamar terem o teto.
        std::env::remove_var(CHILD_ENV);
        return Ok(());
    }
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match run_child(&args) {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Aviso: teto de saída desligado nesta chamada: {error:#}");
            Ok(())
        }
    }
}

fn run_child(args: &[String]) -> Result<i32> {
    let capture_path =
        std::env::temp_dir().join(format!("vostok-saida-{}.tmp", std::process::id()));
    let capture = open_capture(&capture_path)?;
    let mut command = Command::new(std::env::current_exe()?);
    command.args(args).env(CHILD_ENV, "1").stdout(capture);
    // O stderr é retido para sair depois do stdout, na ordem em que o comando os escreve. No
    // terminal ele segue direto: a pergunta de um comando interativo tem de aparecer na hora.
    let errors_path = capture_path.with_extension("err.tmp");
    let interactive = io::stdin().is_terminal() && io::stderr().is_terminal();
    if !interactive {
        command.stderr(open_capture(&errors_path)?);
    }
    let status = command.status()?;
    let bytes = fs::read(&capture_path)?;
    let _ = fs::remove_file(&capture_path);
    let emitted = emit(args, &bytes);
    if !interactive {
        forward_errors(&errors_path);
    }
    emitted?;
    Ok(status.code().unwrap_or(1))
}

/// Prova que o arquivo recebe conteúdo antes de reter a saída nele: sem isso, o erro do filho
/// sumiria junto com o arquivo que não recebe nada.
fn open_capture(path: &Path) -> io::Result<File> {
    let mut file = File::create(path)?;
    let proven = file
        .write_all(b"\n")
        .and_then(|()| file.set_len(0))
        .and_then(|()| file.rewind());
    match proven {
        Ok(()) => Ok(file),
        Err(error) => {
            // O erro a relatar é o da prova.
            let _ = fs::remove_file(path);
            Err(error)
        }
    }
}

/// Copia o stderr retido do filho, sem alterar os bytes, e remove o arquivo.
fn forward_errors(path: &Path) {
    // Melhor esforço: o comando já rodou, e falhar aqui o faria rodar de novo sem o teto.
    if let Ok(bytes) = fs::read(path) {
        let _ = io::stderr().write_all(&bytes);
    }
    let _ = fs::remove_file(path);
}

fn emit(args: &[String], bytes: &[u8]) -> io::Result<()> {
    let text = String::from_utf8_lossy(bytes);
    let call = call_file(args);
    let mut out = io::stdout().lock();
    if text.chars().count() <= OUTPUT_LIMIT {
        out.write_all(bytes)?;
        if let Some(call) = call {
            let _ = fs::remove_file(&call.path);
        }
        return out.flush();
    }
    let Some(call) = call else {
        out.write_all(bytes)?;
        eprintln!("Aviso: nenhum harness encontrado para gravar a saída inteira; a saída segue sem corte.");
        return out.flush();
    };
    match store(&call, bytes) {
        Ok(()) => out.write_all(cut(&text, &call.shown).as_bytes())?,
        Err(error) => {
            out.write_all(bytes)?;
            eprintln!(
                "Aviso: não foi possível gravar a saída inteira em {}: {error}; a saída segue sem corte.",
                call.path.display()
            );
        }
    }
    out.flush()
}

struct CallFile {
    dir: PathBuf,
    path: PathBuf,
    shown: String,
}

fn call_file(args: &[String]) -> Option<CallFile> {
    let harness = Harness::from_current_dir().ok()?;
    let dir = harness
        .path("state")
        .unwrap_or_else(|_| harness.root.join(".state"))
        .join(OUTPUT_DIR);
    let path = dir.join(format!("{}.txt", call_name(args)));
    let shown = harness
        .root
        .parent()
        .and_then(|parent| path.strip_prefix(parent).ok())
        .unwrap_or(&path)
        .display()
        .to_string();
    Some(CallFile { dir, path, shown })
}

/// Nome do arquivo da chamada: a cadeia de subcomandos e o começo do hash de todos os argumentos.
pub fn call_name(args: &[String]) -> String {
    let mut command = crate::cli::Cli::command();
    let mut names = Vec::new();
    for arg in args {
        let Some(sub) = command.find_subcommand(arg).cloned() else {
            break;
        };
        names.push(sub.get_name().to_string());
        command = sub;
    }
    let chain = if names.is_empty() {
        "vostok".to_string()
    } else {
        names.join("-")
    };
    let hash = blake3::hash(args.join("\0").as_bytes()).to_hex();
    format!("{chain}-{}", &hash[..HASH_HEX])
}

/// Corta o texto no último fim de linha que cabe no teto, já contando a linha final.
pub fn cut(text: &str, shown: &str) -> String {
    let total = text.chars().count();
    let reserve = cut_line(total, total, shown, text.lines().count() + 1)
        .chars()
        .count()
        + 1;
    let prefix: String = text.chars().take(OUTPUT_LIMIT - reserve).collect();
    let mut body = match prefix.rfind('\n') {
        Some(end) => prefix[..=end].to_string(),
        None => prefix,
    };
    if !body.ends_with('\n') {
        body.push('\n');
    }
    let line = body.matches('\n').count() + 1;
    let shown_chars = body.chars().count();
    body + &cut_line(shown_chars, total, shown, line) + "\n"
}

fn cut_line(shown_chars: usize, total: usize, shown: &str, line: usize) -> String {
    format!(
        "Saída cortada em {} de {} caracteres. A saída inteira está em {shown}: continue a leitura na linha {line}.",
        pt_number(shown_chars),
        pt_number(total)
    )
}

fn pt_number(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    out
}

fn store(call: &CallFile, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(&call.dir)?;
    let name = call
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = call.dir.join(format!("{name}.{}.tmp", std::process::id()));
    fs::write(&temp, bytes)?;
    if let Err(error) = fs::rename(&temp, &call.path) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    cleanup(&call.dir, &call.path);
    Ok(())
}

fn cleanup(dir: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    let mut kept: Vec<(PathBuf, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("txt") || path == keep {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        if now.duration_since(modified).unwrap_or_default() > MAX_AGE {
            // A limpeza é de melhor esforço: uma falha aqui não pode derrubar o comando (RN-04).
            let _ = fs::remove_file(&path);
            continue;
        }
        kept.push((path, modified));
    }
    kept.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    for (path, _) in kept.into_iter().skip(MAX_FILES - 1) {
        let _ = fs::remove_file(path);
    }
}

/// Saída dividida em partes pedidas com `--parte`, sem gravar arquivo: os blocos são cortados
/// entre si e, quando um bloco sozinho passa do teto, entre linhas.
pub struct Parts<'a> {
    pub title: &'a str,
    pub blocks: &'a [String],
    pub command: &'a str,
}

/// Imprime a parte pedida (a 1, sem `--parte`); a saída que cabe sai inteira, sem marca.
pub fn print_parts(parts: &Parts, parte: Option<u32>) -> Result<()> {
    let whole = parts.blocks.concat();
    let n = parte.unwrap_or(1) as usize;
    if whole.chars().count() <= OUTPUT_LIMIT {
        if n != 1 {
            missing_part(parts.command, n, 1)?;
        }
        print!("{whole}");
        return Ok(());
    }
    let mut blocks = parts.blocks.to_vec();
    if let Some(first) = blocks.first_mut() {
        if let Some(rest) = first.strip_prefix(&format!("{}\n", parts.title)) {
            *first = rest.to_string();
        }
    }
    let bodies = split_bodies(&blocks, part_budget(parts));
    let total = bodies.len();
    if n > total {
        missing_part(parts.command, n, total)?;
    }
    print!("{} (parte {n} de {total})\n{}", parts.title, bodies[n - 1]);
    if n < total {
        print!("{}", continue_line(parts.command, n + 1));
    }
    Ok(())
}

fn missing_part(command: &str, n: usize, total: usize) -> Result<()> {
    let noun = if total == 1 { "parte" } else { "partes" };
    anyhow::bail!(
        "a parte {n} não existe: a saída tem {total} {noun}; a última é `{command} --parte {total}`"
    )
}

fn continue_line(command: &str, next: usize) -> String {
    format!("\nContinua: rode `{command} --parte {next}` e leia a saída inteira.\n")
}

/// Caracteres que sobram para o corpo depois do cabeçalho e da linha `Continua:` mais longos.
fn part_budget(parts: &Parts) -> usize {
    let header = format!("{} (parte 999 de 999)\n", parts.title);
    let overhead = header.chars().count() + continue_line(parts.command, 999).chars().count();
    OUTPUT_LIMIT.saturating_sub(overhead).max(1)
}

/// Corpos das partes: bloco que cabe no resto da parte entra nela; o que só cabe numa parte vazia
/// abre outra; o maior que o orçamento entra por linhas, e a linha maior, em pedaços.
fn split_bodies(blocks: &[String], budget: usize) -> Vec<String> {
    let mut bodies = vec![String::new()];
    let mut used = 0;
    let mut push = |piece: &str, bodies: &mut Vec<String>| {
        let len = piece.chars().count();
        if used + len > budget && used > 0 {
            bodies.push(String::new());
            used = 0;
        }
        if let Some(body) = bodies.last_mut() {
            body.push_str(piece);
        }
        used += len;
    };
    for block in blocks {
        if block.chars().count() <= budget {
            push(block, &mut bodies);
            continue;
        }
        for line in block.split_inclusive('\n') {
            for piece in chunks(line, budget) {
                push(&piece, &mut bodies);
            }
        }
    }
    bodies
}

fn chunks(line: &str, budget: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    chars
        .chunks(budget)
        .map(|chunk| chunk.iter().collect())
        .collect()
}
