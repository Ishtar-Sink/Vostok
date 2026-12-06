//! Espaço das pastas de build: medição e limpeza (SPEC-099).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::Result;
use clap::{Args, Subcommand};

use crate::harness::Harness;
use crate::support::{config_get, frontmatter_get};

const DEFAULT_LIMIT_GB: f64 = 20.0;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const TABLE_HEADER: &str = "| Pasta | Tamanho | Em execução |\n|---|---|---|";
const SKIPPED_DIRS: [&str; 3] = [".git", "node_modules", "target"];

#[derive(Debug, Subcommand)]
pub enum BuildCommand {
    /// Mede as pastas de build do checkout e das worktrees.
    Space,
    /// Limpa as pastas de build na ordem escolhida.
    Clean(CleanArgs),
}

#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
pub struct CleanArgs {
    /// Da maior para a menor, até ficar abaixo do limite, pulando os checkouts em execução.
    #[arg(long)]
    maiores: bool,
    /// Todas as pastas listadas.
    #[arg(long)]
    todas: bool,
    /// Só as pastas do checkout onde o comando roda.
    #[arg(long)]
    atual: bool,
}

pub fn run(command: BuildCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        BuildCommand::Space => space(&harness),
        BuildCommand::Clean(args) => clean(&harness, &args),
    }
}

/// Uma pasta de build de um checkout.
#[derive(Debug, Clone)]
pub struct BuildDir {
    /// Caminho relativo no checkout atual; nas worktrees, o caminho absoluto.
    pub label: String,
    /// Raiz do projeto naquele checkout; a limpeza roda nela.
    pub checkout: PathBuf,
    pub path: PathBuf,
    pub clean: Option<String>,
    pub bytes: u64,
    pub running: bool,
    pub current: bool,
}

#[derive(Debug, Clone)]
pub struct Measure {
    pub dirs: Vec<BuildDir>,
    pub total: u64,
    pub limit: u64,
    pub limit_gb: f64,
}

impl Measure {
    pub fn over(&self) -> bool {
        self.total > self.limit
    }

    /// Limite configurado em GB, sem zeros à direita: `20 GB`, `0 GB`, `0.5 GB`.
    pub fn limit_text(&self) -> String {
        format!("{} GB", self.limit_gb)
    }
}

/// Limite em GB de `build_space.limit_gb`; ausente, inválido ou negativo vale 20.
fn limit_gb(harness: &Harness) -> f64 {
    config_get(&harness.config_file("tasks.yml"), "build_space.limit_gb")
        .ok()
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|gb| gb.is_finite() && *gb >= 0.0)
        .unwrap_or(DEFAULT_LIMIT_GB)
}

fn strip_comment(value: &str) -> &str {
    value.find(" #").map_or(value, |index| &value[..index])
}

fn clean_value(value: &str) -> String {
    let value = strip_comment(value).trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.trim().to_string();
        }
    }
    value.to_string()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Pastas de `build_space.dirs` (`path` e `clean`); vazia ou ausente devolve vazio.
fn configured_dirs(harness: &Harness) -> Vec<(String, Option<String>)> {
    let Ok(content) = fs::read_to_string(harness.config_file("tasks.yml")) else {
        return Vec::new();
    };
    let mut lines = content
        .lines()
        .skip_while(|line| line.trim_end() != "build_space:");
    lines.next();
    let mut dirs_indent = None;
    let mut items: Vec<(Option<String>, Option<String>)> = Vec::new();
    for raw in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = indent_of(raw);
        if indent == 0 {
            break;
        }
        let Some(level) = dirs_indent else {
            if trimmed.starts_with("dirs:") && clean_value(&trimmed["dirs:".len()..]).is_empty() {
                dirs_indent = Some(indent);
            }
            continue;
        };
        if indent < level || (indent == level && !trimmed.starts_with("- ")) {
            break;
        }
        let entry = match trimmed.strip_prefix("- ") {
            Some(rest) => {
                items.push((None, None));
                rest.trim()
            }
            None => trimmed,
        };
        let Some(item) = items.last_mut() else {
            continue;
        };
        if let Some((key, value)) = entry.split_once(':') {
            match key.trim() {
                "path" => item.0 = Some(clean_value(value)),
                "clean" => item.1 = Some(clean_value(value)),
                _ => {}
            }
        }
    }
    items
        .into_iter()
        .filter_map(|(path, clean)| {
            let path = path.filter(|path| !path.is_empty())?;
            Some((path, clean.filter(|clean| !clean.is_empty())))
        })
        .collect()
}

/// Pastas `target` ao lado de um `Cargo.toml`, relativas a `root`, em ordem alfabética.
fn detect_targets(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    collect_targets(root, root, &mut found);
    found.sort();
    found
}

fn collect_targets(root: &Path, dir: &Path, found: &mut Vec<String>) {
    if dir.join("Cargo.toml").is_file() && dir.join("target").is_dir() {
        if let Ok(relative) = dir.join("target").strip_prefix(root) {
            found.push(portable(relative));
        }
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        if !kind.is_dir() || SKIPPED_DIRS.iter().any(|skipped| name == *skipped) {
            continue;
        }
        let path = entry.path();
        if path.join(".git").exists() {
            continue;
        }
        collect_targets(root, &path, found);
    }
}

fn portable(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Comando de limpeza de uma `target` detectada.
fn detected_clean(target: &str) -> String {
    let folder = target.strip_suffix("target").unwrap_or(target);
    let folder = folder.trim_end_matches('/');
    if folder.is_empty() {
        "cargo clean --manifest-path Cargo.toml".to_string()
    } else {
        format!("cargo clean --manifest-path {folder}/Cargo.toml")
    }
}

/// Soma, sem seguir links, o tamanho dos arquivos de `path`; pasta ausente vale 0.
fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            total += dir_size(&entry.path());
        } else if let Ok(meta) = fs::symlink_metadata(entry.path()) {
            total += meta.len();
        }
    }
    total
}

fn git_text(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Raízes do projeto em cada checkout: o atual (`true`) e as worktrees válidas do git (`false`).
/// Fora do git ou com erro, só o atual.
fn checkouts(root: &Path) -> Vec<(PathBuf, bool)> {
    let mut found = vec![(root.to_path_buf(), true)];
    let Some(top) = git_text(root, &["rev-parse", "--show-toplevel"])
        .and_then(|top| fs::canonicalize(top).ok())
    else {
        return found;
    };
    let Ok(offset) = root.strip_prefix(&top) else {
        return found;
    };
    let Some(list) = git_text(root, &["worktree", "list", "--porcelain"]) else {
        return found;
    };
    for block in list.split("\n\n") {
        if block.lines().any(|line| line.starts_with("prunable")) {
            continue;
        }
        let Some(path) = block
            .lines()
            .find_map(|line| line.strip_prefix("worktree "))
        else {
            continue;
        };
        let Ok(path) = fs::canonicalize(path) else {
            continue;
        };
        if path != top {
            found.push((path.join(offset), false));
        }
    }
    found
}

/// Verdadeiro quando alguma tarefa daquele checkout está em execução.
fn running(project_root: &Path, harness_rel: &Path) -> bool {
    let harness = Harness {
        root: project_root.join(harness_rel),
    };
    if !harness.config_file("main.yml").is_file() {
        return false;
    }
    let Ok(tasks) = harness.path("tasks") else {
        return false;
    };
    let wanted = config_get(&harness.config_file("tasks.yml"), "status.in_progress")
        .unwrap_or_else(|_| "in_progress".to_string());
    let subdirs = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default()
    };
    for spec in subdirs(&tasks).into_iter().filter(|path| path.is_dir()) {
        for entry in subdirs(&spec) {
            let status = if entry.is_dir() {
                config_get(&entry.join("estado.yml"), "status").ok()
            } else if is_task_file(&entry) {
                frontmatter_get(&entry, "status").ok()
            } else {
                None
            };
            if status.is_some_and(|status| status == wanted) {
                return true;
            }
        }
    }
    false
}

fn is_task_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("TASK-") && name.ends_with(".md"))
}

pub fn measure(harness: &Harness) -> Result<Measure> {
    let project_root = fs::canonicalize(harness.path("root")?)?;
    let harness_root = fs::canonicalize(&harness.root)?;
    let harness_rel = harness_root
        .strip_prefix(&project_root)
        .map(Path::to_path_buf)
        .unwrap_or_else(|_| PathBuf::from("vostok"));
    let configured = configured_dirs(harness);
    let mut dirs = Vec::new();
    for (checkout, current) in checkouts(&project_root) {
        let entries: Vec<(String, Option<String>)> = if configured.is_empty() {
            detect_targets(&checkout)
                .into_iter()
                .map(|target| {
                    let clean = detected_clean(&target);
                    (target, Some(clean))
                })
                .collect()
        } else {
            configured.clone()
        };
        let busy = running(&checkout, &harness_rel);
        for (relative, clean) in entries {
            let path = checkout.join(&relative);
            let label = if current {
                relative
            } else {
                path.display().to_string()
            };
            dirs.push(BuildDir {
                label,
                checkout: checkout.clone(),
                bytes: dir_size(&path),
                path,
                clean,
                running: busy,
                current,
            });
        }
    }
    let total = dirs.iter().map(|dir| dir.bytes).sum();
    let limit_gb = limit_gb(harness);
    Ok(Measure {
        dirs,
        total,
        limit: (limit_gb * GIB) as u64,
        limit_gb,
    })
}

/// Tamanho legível em base 1024, com uma casa decimal acima de `B`.
pub fn human(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

pub fn table(measure: &Measure) -> String {
    if measure.dirs.is_empty() {
        return "Nenhuma pasta de build.".to_string();
    }
    let mut out = format!("{TABLE_HEADER}\n");
    for dir in &measure.dirs {
        let running = if dir.running { "sim" } else { "não" };
        out.push_str(&format!(
            "| {} | {} | {running} |\n",
            dir.label,
            human(dir.bytes)
        ));
    }
    out.trim_end().to_string()
}

fn space(harness: &Harness) -> Result<()> {
    let measure = measure(harness)?;
    println!("{}", table(&measure));
    println!();
    println!(
        "Total: {} de {}.",
        human(measure.total),
        measure.limit_text()
    );
    if measure.over() {
        println!("Acima do limite: limpe com vostok build clean --maiores");
        crate::support::exit_failure();
    }
    Ok(())
}

/// Roda o comando de limpeza da pasta na raiz do checkout e devolve os bytes liberados.
/// O vostok nunca apaga arquivos por conta própria: só roda o comando configurado.
fn clean_one(dir: &BuildDir) -> Result<u64, String> {
    let Some(command) = &dir.clean else {
        return Err("sem comando de limpeza".to_string());
    };
    if !dir.path.exists() {
        return Ok(0);
    }
    let output = Command::new("sh")
        .args(["-c", command])
        .current_dir(&dir.checkout)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| match output.status.code() {
                Some(code) => format!("código {code}"),
                None => "encerrado por sinal".to_string(),
            });
        return Err(reason);
    }
    Ok(dir.bytes.saturating_sub(dir_size(&dir.path)))
}

/// Pastas a limpar, na ordem da opção; nas maiores, para ao ficar abaixo do limite e pula as em execução.
fn clean_order<'a>(measure: &'a Measure, args: &CleanArgs) -> Vec<&'a BuildDir> {
    let filled = measure.dirs.iter().filter(|dir| dir.bytes > 0);
    if args.todas {
        return filled.collect();
    }
    if args.atual {
        return filled.filter(|dir| dir.current).collect();
    }
    let mut largest: Vec<&BuildDir> = filled.collect();
    largest.sort_by_key(|dir| std::cmp::Reverse(dir.bytes));
    largest
}

fn clean(harness: &Harness, args: &CleanArgs) -> Result<()> {
    let before = measure(harness)?;
    let mut remaining = before.total;
    let mut freed = 0;
    let mut chosen = 0;
    let mut failed = false;
    for dir in clean_order(&before, args) {
        if args.maiores && remaining <= before.limit {
            break;
        }
        if args.maiores && dir.running {
            println!("Pulada (em execução): {}", dir.label);
            continue;
        }
        chosen += 1;
        match clean_one(dir) {
            Ok(bytes) => {
                println!("Limpa: {}: {} liberados", dir.label, human(bytes));
                freed += bytes;
                remaining = remaining.saturating_sub(bytes);
            }
            Err(reason) => {
                println!("Falhou: {}: {reason}", dir.label);
                failed = true;
            }
        }
    }
    if chosen == 0 {
        println!("Nada a limpar.");
    }
    let after = measure(harness)?;
    println!(
        "Liberado: {} no total. Total agora: {} de {}.",
        human(freed),
        human(after.total),
        after.limit_text()
    );
    if args.maiores && after.over() {
        println!("Continua acima do limite: as pastas restantes estão em execução.");
    }
    if failed {
        crate::support::exit_failure();
    }
    Ok(())
}
