//! Comandos `hook`: hooks das ferramentas de agente (SPEC-050).

use std::collections::BTreeMap;
use std::fs;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;

use crate::commands::loops::{self, Counters, Observation, Scope, Signal, Target, LAST_GATE_KEY};
use crate::commands::{spec, task};
use crate::harness::Harness;
use crate::settings_catalog::{locate, Location};

/// Regras que precisam valer antes do primeiro comando do agente, relativas à raiz do harness.
const CORE_FILES: [&str; 2] = ["rules/agent/boundaries.md", "rules/project/security.md"];

/// Limite de caracteres que o Claude Code mostra inline na saída de um hook.
const HOOK_LIMIT: usize = 10_000;

#[derive(Debug, Subcommand)]
pub enum HookCommand {
    /// Imprime o núcleo curto do contexto obrigatório (limites, segurança e a ordem de rodar
    /// `vostok context load`) para o hook de início de sessão.
    SessionStart,
    /// Lê o JSON do hook PreToolUse no stdin e recusa `vostok context load` com a saída
    /// redirecionada, num pipe ou capturada, e a escrita em `config/` do harness (SPEC-092).
    PreBash,
    /// Lê o JSON do hook PreToolUse das ferramentas de edição no stdin e recusa a edição dos
    /// arquivos de config/ do harness, com o local no painel (SPEC-092).
    PreEdit,
}

pub fn run(command: HookCommand) -> Result<()> {
    match command {
        HookCommand::SessionStart => {
            let harness = Harness::from_current_dir()?;
            let mut text = core(&harness);
            if session_source().as_deref() == Some("compact") {
                text.push('\n');
                text.push_str(&where_you_were(&harness));
            }
            let count = text.chars().count();
            if count >= HOOK_LIMIT {
                let warning = format!(
                    "Aviso: o núcleo tem {count} caracteres, acima do limite de 10.000 do hook; \
                     rode `vostok context load` agora."
                );
                eprintln!("{warning}");
                text.push_str(&format!("\n{warning}\n"));
            }
            print!("{text}");
            Ok(())
        }
        HookCommand::PreBash => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            if let Some((command, cwd)) = bash_command(&input) {
                if let Some(discard) = discarded_load(&command) {
                    let detail = format!("`vostok context load` {}", discard.reason());
                    let reason = deny_reason(discard);
                    println!("{}", refuse(&command, &cwd, LOAD_RULE, &detail, reason));
                } else if let Some(file) = config_write(&command, &cwd) {
                    let detail = format!("escrita em config/{file}");
                    let reason = config_reason(&locate(&file, None));
                    println!("{}", refuse(&command, &cwd, CONFIG_RULE, &detail, reason));
                }
            }
            Ok(())
        }
        HookCommand::PreEdit => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            if let Some(denial) = edit_denial(&input) {
                println!("{denial}");
            }
            Ok(())
        }
    }
}

/// Comando de shell do PreToolUse do Bash e o diretório dele; qualquer outra entrada é ignorada
/// sem erro, para que o hook nunca bloqueie a ferramenta por uma entrada que não entende.
fn bash_command(input: &str) -> Option<(String, PathBuf)> {
    let value: serde_json::Value = serde_json::from_str(input).ok()?;
    if value["tool_name"] != "Bash" {
        return None;
    }
    let command = value["tool_input"]["command"].as_str()?.to_owned();
    Some((command, input_cwd(&value)?))
}

fn input_cwd(value: &serde_json::Value) -> Option<PathBuf> {
    match value["cwd"].as_str() {
        Some(cwd) => Some(PathBuf::from(cwd)),
        None => crate::support::current_dir().ok(),
    }
}

/// Regra do hook para o carregamento do contexto com a saída descartada.
const LOAD_RULE: &str = "context-load";

/// Regra do hook para a escrita em `config/` do harness.
const CONFIG_RULE: &str = "config-harness";

fn deny_reason(discard: Discard) -> String {
    format!(
        "Recusado pelo harness: `vostok context load` com a saída {}. Execute-o sem \
         redirecionamento, pipe ou captura e leia a saída inteira (SPEC-050 RF-03).",
        discard.reason()
    )
}

const CONFIG_DENIAL: &str =
    "Recusado pelo harness: a configuração do harness só muda pelo painel. Abra o painel \
     (vostok painel) em";

fn config_reason(location: &Location) -> String {
    format!(
        "{CONFIG_DENIAL} {} ({}).",
        location.panel_path, location.url
    )
}

fn config_deny(location: &Location) -> serde_json::Value {
    deny_with(config_reason(location))
}

/// Recusa do `pre-bash`: o motivo, com o bloco de voltas quando a regra repetiu acima do teto.
fn refuse(
    command: &str,
    cwd: &Path,
    rule: &str,
    detail: &str,
    reason: String,
) -> serde_json::Value {
    let block = hook_loop_block(command, cwd, rule, detail);
    if block.is_empty() {
        deny_with(reason)
    } else {
        deny_with(format!("{reason}\n\n{block}"))
    }
}

/// Conta a recusa da regra e, acima do teto, grava a volta na spec citada no comando ou no
/// registro do harness; sem harness ou sem volta, devolve vazio.
fn hook_loop_block(command: &str, cwd: &Path, rule: &str, detail: &str) -> String {
    let Ok(harness) = Harness::locate(&crate::support::lexical(cwd)) else {
        return String::new();
    };
    let scope = cited_spec(&harness, command).map_or(Scope::Harness, Scope::Spec);
    let target = Target::Rule(rule.to_string());
    let mut counters = Counters::open(&harness, &scope);
    let count = counters.tally(&loops::counter_key(Signal::HookRefusal, &target));
    counters.save();
    let observation = Observation {
        signal: Signal::HookRefusal,
        target,
        signature: loops::signature(&[rule]),
        count,
        detail: detail.to_string(),
    };
    match loops::observe(&harness, &scope, observation) {
        Some(found) => loops::block_for(&harness, &scope, &[found]),
        None => String::new(),
    }
}

/// Primeira spec existente que o texto do comando cita pelo ID.
fn cited_spec(harness: &Harness, command: &str) -> Option<String> {
    let prefix = crate::support::config_get(&harness.config_file("specs.yml"), "id.prefix")
        .unwrap_or_else(|_| "SPEC".to_string());
    let chars: Vec<char> = command.chars().collect();
    let needle: Vec<char> = format!("{prefix}-").chars().collect();
    let mut index = 0;
    while index + needle.len() <= chars.len() {
        let before_ok = index == 0 || !chars[index - 1].is_alphanumeric();
        if before_ok && chars[index..index + needle.len()] == needle[..] {
            let start = index + needle.len();
            let digits: String = chars[start..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                let id = format!("{prefix}-{digits}");
                if spec::autonomy_state(harness, &id).is_ok() {
                    return Some(id);
                }
            }
        }
        index += 1;
    }
    None
}

/// Origem da sessão (`source`) no JSON do stdin do hook `SessionStart`; sem stdin ou com
/// entrada inválida, `None`.
fn session_source() -> Option<String> {
    if std::io::stdin().is_terminal() {
        return None;
    }
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let value: serde_json::Value = serde_json::from_str(&input).ok()?;
    value["source"].as_str().map(str::to_owned)
}

/// Status de tarefa que entram em "Onde você estava", na ordem em que aparecem.
const WORKING_STATUSES: [&str; 4] = ["in_progress", "queued", "awaiting_review", "executed"];

type TasksByStatus = Vec<(String, Vec<String>)>;

/// Seção da retomada depois de uma compactação: specs com aval e tarefas em andamento.
fn where_you_were(harness: &Harness) -> String {
    let mut text = String::from("## Onde você estava\n\n");
    let autonomies: BTreeMap<String, spec::Autonomy> = spec::active_autonomies(harness)
        .into_iter()
        .map(|(id, autonomy, _)| (id, autonomy))
        .collect();
    let tasks = working_tasks(harness);
    let mut ids: Vec<&String> = autonomies.keys().chain(tasks.keys()).collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        text.push_str(
            "Nenhum trabalho em andamento: nenhuma spec com aval ativo nem tarefa em execução, \
             na fila, aguardando revisão ou executada.\n",
        );
        return text;
    }
    for (position, id) in ids.into_iter().enumerate() {
        if position > 0 {
            text.push('\n');
        }
        let scope = Scope::Spec(id.clone());
        text.push_str(&format!("### {id}\n\n"));
        let autonomy = autonomies.get(id);
        match autonomy {
            Some(autonomy) => {
                text.push_str(&format!(
                    "- Aval: ativo até {}, desde {}.\n",
                    autonomy.ate, autonomy.data
                ));
                let gate = Counters::open(harness, &scope)
                    .text(LAST_GATE_KEY)
                    .unwrap_or_else(|| "não registrado.".to_string());
                text.push_str(&format!("- Último portão: {gate}\n"));
            }
            None => text.push_str("- Aval: nenhum ativo.\n"),
        }
        if let Some(by_status) = tasks.get(id) {
            for (status, ids) in by_status {
                text.push_str(&format!("- Tarefas {status}: {}\n", ids.join(", ")));
            }
        }
        let mut open = loops::list(harness, &scope);
        if let Some(autonomy) = autonomy {
            open.retain(|found| found.date >= autonomy.data);
        }
        if open.is_empty() {
            text.push_str("- Voltas abertas: nenhuma.\n");
        } else {
            text.push_str("- Voltas abertas:\n");
            open.reverse();
            for found in open.iter().take(5) {
                text.push_str(&format!(
                    "  - {} em {}: {} de {} ({})\n",
                    found.signal.key(),
                    found.target,
                    found.count,
                    found.limit,
                    found.date
                ));
            }
            if open.len() > 5 {
                text.push_str(&format!("  - e mais {}.\n", open.len() - 5));
            }
        }
    }
    text
}

/// Tarefas em andamento por spec: status configurado e os IDs, na ordem de `WORKING_STATUSES`.
fn working_tasks(harness: &Harness) -> BTreeMap<String, TasksByStatus> {
    let mut result = BTreeMap::new();
    let Ok(root) = harness.path("tasks") else {
        return result;
    };
    let Ok(read) = fs::read_dir(&root) else {
        return result;
    };
    let tasks_config = harness.config_file("tasks.yml");
    let names: Vec<String> = WORKING_STATUSES
        .iter()
        .map(|status| {
            crate::support::config_get(&tasks_config, &format!("status.{status}"))
                .unwrap_or_else(|_| (*status).to_string())
        })
        .collect();
    let mut folders: Vec<PathBuf> = read
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    folders.sort();
    for folder in folders {
        let spec_id = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if spec_id.starts_with('.') || !folder.is_dir() {
            continue;
        }
        let Ok(entries) = task::task_entries(&folder) else {
            continue;
        };
        let mut found: Vec<Vec<String>> = vec![Vec::new(); names.len()];
        for entry in entries {
            let Ok(status) = task::TaskDoc::at(&entry).get("status") else {
                continue;
            };
            let Some(index) = names.iter().position(|name| *name == status) else {
                continue;
            };
            let id = entry
                .file_name()
                .map(|name| name.to_string_lossy().trim_end_matches(".md").to_string())
                .unwrap_or_default();
            found[index].push(id);
        }
        let by_status: TasksByStatus = names
            .iter()
            .cloned()
            .zip(found)
            .filter(|(_, ids)| !ids.is_empty())
            .collect();
        if !by_status.is_empty() {
            result.insert(spec_id, by_status);
        }
    }
    result
}

fn deny_with(reason: String) -> serde_json::Value {
    serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason
        }
    })
}

/// Arquivo de `config/` do harness do projeto que `path` aponta, relativo a `config/`; a fonte do
/// harness em `packages/harness` não conta (CB-05).
fn config_file_of(path: &str, cwd: &Path) -> Option<String> {
    let joined = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        cwd.join(path)
    };
    let file = crate::support::lexical(&joined);
    let harness = Harness::locate(&crate::support::lexical(cwd)).ok()?;
    if harness.root.ends_with("packages/harness") {
        return None;
    }
    let relative = file.strip_prefix(harness.root.join("config")).ok()?;
    let name = relative.to_string_lossy().into_owned();
    (!name.is_empty()).then_some(name)
}

/// Chave única que o texto `old` cobre no conteúdo; `None` quando cobre várias ou não se acha.
fn edited_key(content: &str, old: &str) -> Option<String> {
    let index = content.find(old)?;
    let first = content[..index].matches('\n').count();
    let last = first + old.trim_end_matches('\n').matches('\n').count();
    let nodes = crate::settings::key_nodes(content);
    let lines: Vec<&str> = content.lines().collect();
    let mut found: Option<String> = None;
    for line in first..=last {
        let text = lines.get(line)?.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let owner = nodes
            .iter()
            .filter(|node| node.start <= line && line <= node.end)
            .max_by_key(|node| node.indent)?;
        match &found {
            Some(path) if *path != owner.path => return None,
            _ => found = Some(owner.path.clone()),
        }
    }
    found
}

fn edit_denial(input: &str) -> Option<serde_json::Value> {
    let value: serde_json::Value = serde_json::from_str(input).ok()?;
    let tool = value["tool_name"].as_str()?;
    if !matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit") {
        return None;
    }
    let path = value["tool_input"]["file_path"]
        .as_str()
        .or_else(|| value["tool_input"]["notebook_path"].as_str())?;
    let cwd = input_cwd(&value)?;
    let name = config_file_of(path, &cwd)?;
    let content = fs::read_to_string(
        Harness::locate(&crate::support::lexical(&cwd))
            .ok()?
            .root
            .join("config")
            .join(&name),
    )
    .unwrap_or_default();
    let key_of = |item: &serde_json::Value| {
        item["old_string"]
            .as_str()
            .and_then(|old| edited_key(&content, old))
    };
    let key = match tool {
        "Edit" => key_of(&value["tool_input"]),
        "MultiEdit" => {
            let keys: Vec<Option<String>> = value["tool_input"]["edits"]
                .as_array()
                .map(|edits| edits.iter().map(key_of).collect())
                .unwrap_or_default();
            match keys.first() {
                Some(first) if keys.iter().all(|key| key == first) => first.clone(),
                _ => None,
            }
        }
        _ => None,
    };
    Some(config_deny(&locate(&name, key.as_deref())))
}

/// Palavras do comando de shell por comando simples, com os alvos de redirecionamento de saída
/// em `redirects`; aspas e `\` agrupam sem expandir variáveis.
#[derive(Default)]
struct Simple {
    words: Vec<String>,
    redirects: Vec<String>,
}

fn flush(word: &mut String, started: &mut bool, mode: &mut u8, current: &mut Simple) {
    if *started {
        let text = std::mem::take(word);
        match *mode {
            1 => current.redirects.push(text),
            2 => {}
            _ => current.words.push(text),
        }
        *mode = 0;
        *started = false;
    }
}

fn simple_commands(command: &str) -> Vec<Simple> {
    let chars: Vec<char> = command.chars().collect();
    let mut out = Vec::new();
    let mut current = Simple::default();
    let mut word = String::new();
    let mut started = false;
    // 0 = palavra comum, 1 = alvo de saída, 2 = origem de entrada (descartada)
    let mut mode: u8 = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\'' => {
                started = true;
                while i < chars.len() && chars[i] != '\'' {
                    word.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                started = true;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    word.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '\\' => {
                started = true;
                if i < chars.len() {
                    if chars[i] != '\n' {
                        word.push(chars[i]);
                    }
                    i += 1;
                }
            }
            '>' | '<' => {
                if c == '>' && started && word.chars().all(|d| d.is_ascii_digit()) {
                    word.clear();
                    started = false;
                } else {
                    flush(&mut word, &mut started, &mut mode, &mut current);
                }
                if c == '<' {
                    mode = 2;
                } else if chars.get(i) == Some(&'&') {
                    i += 1;
                    while chars
                        .get(i)
                        .is_some_and(|d| d.is_ascii_digit() || *d == '-')
                    {
                        i += 1;
                    }
                } else {
                    if chars.get(i) == Some(&'>') {
                        i += 1;
                    }
                    mode = 1;
                }
            }
            '&' if chars.get(i) == Some(&'>') => {
                flush(&mut word, &mut started, &mut mode, &mut current);
                i += 1;
                if chars.get(i) == Some(&'>') {
                    i += 1;
                }
                mode = 1;
            }
            ';' | '&' | '|' | '\n' => {
                flush(&mut word, &mut started, &mut mode, &mut current);
                if matches!(chars.get(i), Some('&' | '|')) && c != ';' && c != '\n' {
                    i += 1;
                }
                mode = 0;
                out.push(std::mem::take(&mut current));
            }
            c if c.is_whitespace() => flush(&mut word, &mut started, &mut mode, &mut current),
            c => {
                started = true;
                word.push(c);
            }
        }
    }
    flush(&mut word, &mut started, &mut mode, &mut current);
    out.push(current);
    out
}

/// Arquivo de `config/` do harness em que `command` escreve, quando escreve (CB-04: leitura passa).
fn config_write(command: &str, cwd: &Path) -> Option<String> {
    let mut cwd = cwd.to_path_buf();
    for simple in simple_commands(command) {
        let hit = |path: &String| config_file_of(path, &cwd);
        if let Some(file) = simple.redirects.iter().find_map(hit) {
            return Some(file);
        }
        let Some((name, args)) = simple.words.split_first() else {
            continue;
        };
        let name = name.rsplit('/').next().unwrap_or(name);
        let plain = || args.iter().filter(|arg| !arg.starts_with('-'));
        let written = match name {
            "cd" => {
                if let Some(dir) = args.first() {
                    cwd = crate::support::lexical(&cwd.join(dir));
                }
                None
            }
            "tee" | "mv" | "rm" => plain().find_map(hit),
            "cp" => plain().next_back().and_then(hit),
            "sed"
                if args.iter().any(|arg| {
                    arg == "--in-place" || arg.starts_with("--in-place=") || is_inplace(arg)
                }) =>
            {
                plain().next_back().and_then(hit)
            }
            _ => None,
        };
        if written.is_some() {
            return written;
        }
    }
    None
}

/// `-i` ou `-i<sufixo>` do `sed`, sem confundir com outras opções curtas.
fn is_inplace(arg: &str) -> bool {
    arg.starts_with("-i") && !arg.starts_with("--")
}

fn core(harness: &Harness) -> String {
    let mut text = format!(
        "# Núcleo do contexto obrigatório do harness\n\nRaiz do harness: `{}`\n",
        harness.root.display()
    );
    for item in CORE_FILES {
        let Ok(content) = fs::read_to_string(harness.root.join(item)) else {
            continue;
        };
        text.push_str(&format!("\n--- arquivo: {item} ---\n\n{content}"));
        if !content.ends_with('\n') {
            text.push('\n');
        }
    }
    text.push_str(
        "\n## Próximo passo obrigatório\n\nRode agora `vostok context load` e leia a saída \
         inteira, sem redirecionar, filtrar nem capturar: ela traz as demais regras, os templates \
         de resposta e a persona. Rode de novo depois de cada compactação ou limpeza da conversa.\n",
    );
    text
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Discard {
    Redirected,
    Piped,
    Captured,
}

impl Discard {
    fn reason(self) -> &'static str {
        match self {
            Discard::Redirected => "redirecionada",
            Discard::Piped => "num pipe",
            Discard::Captured => "capturada",
        }
    }
}

/// Indica se `command` roda `vostok context load` com a saída descartada para o agente.
fn discarded_load(command: &str) -> Option<Discard> {
    Scanner::new(command).run()
}

/// Abertura de shell que muda o contexto dos caracteres seguintes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Top,
    Substitution,
    Backtick,
    ProcessIn,
    ProcessOut,
    Subshell,
    Group,
    DoubleQuote,
    Heredoc,
}

impl Open {
    fn captures(self) -> bool {
        matches!(
            self,
            Open::Substitution | Open::Backtick | Open::ProcessIn | Open::ProcessOut
        )
    }

    fn closed_by_paren(self) -> bool {
        matches!(
            self,
            Open::Substitution | Open::ProcessIn | Open::ProcessOut | Open::Subshell
        )
    }
}

/// Palavras de um nível da pilha: a palavra em leitura e as últimas do comando simples.
struct Frame {
    open: Open,
    word: String,
    word_started: bool,
    quoted: bool,
    recent: Vec<String>,
}

impl Frame {
    fn new(open: Open) -> Self {
        Self {
            open,
            word: String::new(),
            word_started: false,
            quoted: false,
            recent: Vec::new(),
        }
    }

    fn push_char(&mut self, c: char) {
        self.word.push(c);
        self.word_started = true;
    }

    /// Marca a palavra atual como tendo texto entre aspas, escapado ou substituído, que não
    /// conta como a palavra literal `vostok`, `context` ou `load`.
    fn quote_word(&mut self) {
        self.word_started = true;
        self.quoted = true;
    }

    /// Fecha a palavra atual e diz se ela completou `vostok context load`.
    fn finish_word(&mut self) -> bool {
        if !self.word_started {
            return false;
        }
        let word = std::mem::take(&mut self.word);
        self.word_started = false;
        if std::mem::take(&mut self.quoted) {
            self.recent.clear();
            return false;
        }
        self.recent.push(word);
        if self.recent.len() > 3 {
            self.recent.remove(0);
        }
        is_load(&self.recent)
    }

    fn end_command(&mut self) -> bool {
        let found = self.finish_word();
        self.recent.clear();
        found
    }

    /// Descarta a palavra atual quando ela é só o número do descritor de um redirecionamento.
    fn take_descriptor(&mut self) -> Option<String> {
        let is_descriptor = self.word_started
            && !self.quoted
            && !self.word.is_empty()
            && self.word.chars().all(|c| c.is_ascii_digit());
        if !is_descriptor {
            return None;
        }
        self.word_started = false;
        Some(std::mem::take(&mut self.word))
    }
}

fn is_load(words: &[String]) -> bool {
    matches!(words, [vostok, context, load]
        if (vostok == "vostok" || vostok.ends_with("/vostok"))
            && context == "context"
            && load == "load")
}

/// O que um trecho de primeiro nível do comando faz com uma carga do contexto.
#[derive(Default)]
struct Segment {
    load: bool,
    captured: bool,
    piped: bool,
    redirected: bool,
}

impl Segment {
    fn verdict(&self) -> Option<Discard> {
        if !self.load {
            None
        } else if self.captured {
            Some(Discard::Captured)
        } else if self.piped {
            Some(Discard::Piped)
        } else if self.redirected {
            Some(Discard::Redirected)
        } else {
            None
        }
    }
}

/// Heredoc (`<<`) à espera do corpo ou com o corpo em leitura.
struct Heredoc {
    delimiter: String,
    strip_tabs: bool,
    quoted: bool,
}

/// Leitor de caracteres do comando de shell, com aspas, escapes e uma pilha de aberturas.
struct Scanner {
    chars: Vec<char>,
    pos: usize,
    frames: Vec<Frame>,
    segment: Segment,
    pending: Vec<Heredoc>,
    body: Option<Heredoc>,
}

impl Scanner {
    fn new(command: &str) -> Self {
        Self {
            chars: command.chars().collect(),
            pos: 0,
            frames: vec![Frame::new(Open::Top)],
            segment: Segment::default(),
            pending: Vec::new(),
            body: None,
        }
    }

    fn run(mut self) -> Option<Discard> {
        while let Some(c) = self.next() {
            let verdict = match self.top().open {
                Open::DoubleQuote => {
                    self.double_quoted(c);
                    None
                }
                Open::Heredoc => {
                    self.heredoc_body(c);
                    None
                }
                _ => self.code(c),
            };
            if verdict.is_some() {
                return verdict;
            }
        }
        while self.frames.len() > 1 {
            self.end_command();
            self.frames.pop();
        }
        self.end_command();
        self.segment.verdict()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied();
        self.pos += 1;
        c
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, expected: char) -> bool {
        let matched = self.peek() == Some(expected);
        if matched {
            self.pos += 1;
        }
        matched
    }

    fn top(&mut self) -> &mut Frame {
        self.frames
            .last_mut()
            .expect("a pilha sempre tem o primeiro nível")
    }

    fn note(&mut self, found: bool) {
        if found {
            self.segment.load = true;
            self.segment.captured |= self.frames.iter().any(|frame| frame.open.captures());
        }
    }

    fn finish_word(&mut self) {
        let found = self.top().finish_word();
        self.note(found);
    }

    fn end_command(&mut self) {
        let found = self.top().end_command();
        self.note(found);
    }

    fn push(&mut self, open: Open) {
        self.top().quote_word();
        self.frames.push(Frame::new(open));
    }

    fn pop(&mut self) {
        self.end_command();
        self.frames.pop();
    }

    /// Fecha um comando; no primeiro nível, fecha também o trecho e devolve o veredito dele.
    fn separator(&mut self) -> Option<Discard> {
        self.end_command();
        if self.frames.len() > 1 {
            return None;
        }
        std::mem::take(&mut self.segment).verdict()
    }

    fn at_boundary(&self) -> bool {
        self.peek()
            .is_none_or(|c| c.is_whitespace() || ";|&<>()".contains(c))
    }

    fn code(&mut self, c: char) -> Option<Discard> {
        match c {
            '\n' => {
                let verdict = self.separator();
                self.start_heredoc();
                return verdict;
            }
            ';' => return self.separator(),
            '&' => return self.ampersand(),
            '|' => return self.bar(),
            '>' => self.greater(),
            '<' => {
                if self.eat('(') {
                    self.push(Open::ProcessIn);
                } else if self.eat('<') {
                    self.finish_word();
                    if !self.eat('<') {
                        self.queue_heredoc();
                    }
                } else {
                    self.finish_word();
                }
            }
            '(' => {
                self.finish_word();
                self.frames.push(Frame::new(Open::Subshell));
            }
            ')' if self.top().open.closed_by_paren() => self.pop(),
            '`' if self.top().open == Open::Backtick => self.pop(),
            '`' => self.push(Open::Backtick),
            '$' if self.eat('(') => self.push(Open::Substitution),
            '"' => self.push(Open::DoubleQuote),
            '\'' => self.single_quoted(),
            '\\' => self.escaped(),
            '{' if !self.top().word_started && self.at_boundary() => {
                self.end_command();
                self.frames.push(Frame::new(Open::Group));
            }
            '}' if !self.top().word_started
                && self.top().open == Open::Group
                && self.at_boundary() =>
            {
                self.pop()
            }
            '#' if !self.top().word_started => self.comment(),
            c if c.is_whitespace() || c == ')' => self.finish_word(),
            c => self.top().push_char(c),
        }
        None
    }

    fn double_quoted(&mut self, c: char) {
        match c {
            '"' => {
                self.frames.pop();
            }
            '\\' => {
                self.next();
            }
            '$' if self.eat('(') => self.frames.push(Frame::new(Open::Substitution)),
            '`' => self.frames.push(Frame::new(Open::Backtick)),
            _ => {}
        }
    }

    /// Lê o delimitador depois de `<<` e deixa o heredoc na fila até o fim da linha.
    fn queue_heredoc(&mut self) {
        let strip_tabs = self.eat('-');
        while self.peek().is_some_and(|c| c == ' ' || c == '\t') {
            self.pos += 1;
        }
        let (delimiter, quoted) = self.delimiter();
        if !delimiter.is_empty() {
            self.pending.push(Heredoc {
                delimiter,
                strip_tabs,
                quoted,
            });
        }
    }

    /// Delimitador do heredoc, sem aspas nem `\`, e se alguma delas apareceu.
    fn delimiter(&mut self) -> (String, bool) {
        let mut text = String::new();
        let mut quoted = false;
        while let Some(c) = self.peek() {
            if c.is_whitespace() || ";|&<>()".contains(c) {
                break;
            }
            self.pos += 1;
            if matches!(c, '\'' | '"' | '\\') {
                quoted = true;
            } else {
                text.push(c);
            }
        }
        (text, quoted)
    }

    /// Depois do fim da linha, abre o corpo do próximo heredoc da fila: com delimitador entre
    /// aspas o corpo é só texto e é pulado; sem aspas, vira um nível que ainda vê `$(` e crase.
    fn start_heredoc(&mut self) {
        while self.body.is_none() && !self.pending.is_empty() {
            let heredoc = self.pending.remove(0);
            if heredoc.quoted {
                while self.pos < self.chars.len() {
                    if self.take_delimiter_line(&heredoc) {
                        break;
                    }
                    self.skip_line();
                }
            } else {
                self.frames.push(Frame::new(Open::Heredoc));
                self.body = Some(heredoc);
                self.close_heredoc_at_line();
            }
        }
    }

    fn line_ahead(&self) -> (String, usize) {
        let mut end = self.pos;
        while end < self.chars.len() && self.chars[end] != '\n' {
            end += 1;
        }
        (self.chars[self.pos..end].iter().collect(), end)
    }

    fn skip_line(&mut self) {
        let (_, end) = self.line_ahead();
        self.pos = (end + 1).min(self.chars.len());
    }

    /// Consome a linha seguinte se ela é o delimitador do heredoc.
    fn take_delimiter_line(&mut self, heredoc: &Heredoc) -> bool {
        let (line, end) = self.line_ahead();
        let line = if heredoc.strip_tabs {
            line.trim_start_matches('\t')
        } else {
            line.as_str()
        };
        if line != heredoc.delimiter {
            return false;
        }
        self.pos = (end + 1).min(self.chars.len());
        true
    }

    /// Se a linha seguinte fecha o heredoc aberto, consome-a e volta ao nível de baixo.
    fn close_heredoc_at_line(&mut self) {
        let Some(heredoc) = self.body.take() else {
            return;
        };
        if self.pos >= self.chars.len() || !self.take_delimiter_line(&heredoc) {
            self.body = Some(heredoc);
            return;
        }
        self.frames.pop();
        self.start_heredoc();
    }

    fn heredoc_body(&mut self, c: char) {
        match c {
            '\n' => self.close_heredoc_at_line(),
            '\\' => {
                self.next();
            }
            '$' if self.eat('(') => self.frames.push(Frame::new(Open::Substitution)),
            '`' => self.frames.push(Frame::new(Open::Backtick)),
            _ => {}
        }
    }

    fn ampersand(&mut self) -> Option<Discard> {
        if self.eat('&') {
            return self.separator();
        }
        if self.eat('>') {
            self.finish_word();
            self.eat('>');
            self.segment.redirected = true;
            return None;
        }
        self.separator()
    }

    fn bar(&mut self) -> Option<Discard> {
        if self.eat('|') {
            return self.separator();
        }
        self.eat('&');
        self.segment.piped = true;
        self.end_command();
        None
    }

    fn greater(&mut self) {
        if self.eat('(') {
            self.push(Open::ProcessOut);
            return;
        }
        let descriptor = self.top().take_descriptor();
        if descriptor.is_none() {
            self.finish_word();
        }
        if self.eat('&') {
            let mut target = String::new();
            while let Some(c) = self.peek().filter(|c| c.is_ascii_digit() || *c == '-') {
                target.push(c);
                self.pos += 1;
            }
            let joins_stderr = descriptor.as_deref() == Some("2") && target == "1";
            if !(joins_stderr && self.at_boundary()) {
                self.segment.redirected = true;
            }
            return;
        }
        if !self.eat('>') {
            self.eat('|');
        }
        self.segment.redirected = true;
    }

    fn single_quoted(&mut self) {
        self.top().quote_word();
        while let Some(c) = self.next() {
            if c == '\'' {
                break;
            }
        }
    }

    fn escaped(&mut self) {
        if self.eat('\n') {
            return;
        }
        self.top().quote_word();
        self.next();
    }

    fn comment(&mut self) {
        while self.peek().is_some_and(|c| c != '\n') {
            self.pos += 1;
        }
    }
}
