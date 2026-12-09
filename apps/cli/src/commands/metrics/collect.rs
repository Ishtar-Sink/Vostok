//! `vostok metrics collect`: lê as linhas novas das transcrições da sessão e soma nos arquivos de
//! métricas. Nunca muda o código de saída do hook (RN-01): toda falha vira aviso no stderr.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::Value;

use super::attribution::{self, Ids, ScopeState, Target};
use super::cursors::{cursors_path, locks_dir, Cursor, Cursors, Lock, RECENT_IDS_WINDOW};
use super::store::{self, Pending};
use super::transcript::{read_from, read_lines, Call, Event};
use super::{estimate, load_config, task_prep, MetricsConfig, Tool};
use crate::harness::Harness;
use crate::manifest::VERSION;
use crate::support::sha256_hex;

/// Prefixo do SHA-256 que substitui um ID de mensagem com caracteres fora do formato do cursor.
const HASHED_ID_LEN: usize = 16;
const STOP_EVENT: &str = "Stop";
const TRANSCRIPT_SOURCE: &str = "transcript";
const ESTIMATE_SOURCE: &str = "estimate";

pub fn run(tool: Tool) -> Result<()> {
    let Ok(harness) = Harness::from_current_dir() else {
        return Ok(());
    };
    let config = load_config(&harness);
    if !config.enabled {
        return Ok(());
    }
    let mut input = String::new();
    let outcome = std::io::stdin()
        .read_to_string(&mut input)
        .context("stdin do hook não foi lido")
        .and_then(|_| collect(&harness, &config, &input, tool));
    if let Err(error) = outcome {
        eprintln!("Aviso: a coleta de métricas não gravou nada: {error:#}");
    }
    Ok(())
}

/// O que a leitura de uma coleta acumula entre as transcrições.
struct Session<'a> {
    config: &'a MetricsConfig,
    ids: Ids,
    cursors: Cursors,
    pending: Pending,
    /// Somas das ondas, repartidas entre as tarefas antes da gravação (RF-06).
    waves: Pending,
    /// Somas dos subagentes de preparo, divididas entre as tarefas do conjunto antes da gravação (RF-19).
    preps: Pending,
}

impl Session<'_> {
    fn sink(&mut self, scope: &ScopeState) -> &mut Pending {
        if scope.is_wave() {
            &mut self.waves
        } else {
            &mut self.pending
        }
    }

    fn place(&mut self, reading: &Reading) -> (&mut Pending, Target) {
        if reading.prep.is_empty() {
            let target = reading.scope.target();
            return (self.sink(&reading.scope), target);
        }
        (&mut self.preps, task_prep::group_target(&reading.prep))
    }
}

/// Leitura de uma transcrição: o escopo, o conjunto de preparo do subagente e se é a principal.
struct Reading {
    scope: ScopeState,
    prep: Vec<(String, String)>,
    main: bool,
}

/// Campos do JSON que o hook entrega no stdin.
struct Hook {
    main: PathBuf,
    stop: bool,
}

fn parse_hook(input: &str) -> Result<Hook> {
    let hook: Value = serde_json::from_str(input).context("o stdin não é o JSON do hook")?;
    let field = |name: &str| {
        hook[name]
            .as_str()
            .map(str::to_string)
            .with_context(|| format!("o JSON do hook não tem o campo {name}"))
    };
    let main = PathBuf::from(field("transcript_path")?);
    let stop = field("hook_event_name")? == STOP_EVENT;
    if !main.is_file() {
        bail!("transcrição {} não existe", main.display());
    }
    Ok(Hook { main, stop })
}

fn collect(harness: &Harness, config: &MetricsConfig, input: &str, tool: Tool) -> Result<()> {
    let hook = parse_hook(input)?;
    let _lock = Lock::acquire(&locks_dir(harness), "cursors")?;
    let path = cursors_path(harness);
    let saved = Cursors::load(&path);
    let mut session = Session {
        config,
        ids: Ids::load(harness),
        cursors: saved.clone(),
        pending: Pending::default(),
        waves: Pending::default(),
        preps: Pending::default(),
    };
    let source = match tool {
        Tool::ClaudeCode => read_transcripts(&mut session, &hook)?,
        Tool::Codex => estimate_main(&mut session, &hook)?,
    };
    let nothing = session.pending.is_empty() && session.waves.is_empty();
    if nothing && session.preps.is_empty() && session.cursors == saved {
        return Ok(());
    }
    attribution::spread_waves(&session.waves, &mut session.pending);
    task_prep::spread_preps(&session.preps, &mut session.pending);
    join_spec_stages(&mut session.pending);
    let weights = &config.weights;
    store::flush(harness, &session.pending, weights, VERSION, source)?;
    session.cursors.save(&path)
}

/// Leitura da principal e dos subagentes do Claude Code (RF-03).
fn read_transcripts(session: &mut Session, hook: &Hook) -> Result<&'static str> {
    let (new_calls, scope) = process(session, &hook.main, None)?;
    for subagent in subagent_transcripts(&hook.main) {
        process(session, &subagent, Some(&scope))?;
    }
    if hook.stop && new_calls > 0 {
        session.sink(&scope).add_turn(&scope.target());
    }
    Ok(TRANSCRIPT_SOURCE)
}

/// Estimativa pelos bytes novos da principal, sem separar cache nem contar chamadas (RF-04).
fn estimate_main(session: &mut Session, hook: &Hook) -> Result<&'static str> {
    let key = hook.main.to_string_lossy().into_owned();
    let mut cursor = session
        .cursors
        .entries
        .get(&key)
        .cloned()
        .unwrap_or_default();
    let chunk = read_lines(&hook.main, cursor.offset)?;
    warn_restarted(chunk.restarted, &hook.main);
    let mut scope = ScopeState::from_pairs(&cursor.scope);
    let bytes = estimate::estimate(&chunk.lines, &mut scope, &session.ids);
    for ((wave, target), count) in &bytes {
        let pending = if *wave {
            &mut session.waves
        } else {
            &mut session.pending
        };
        pending.deltas.entry(target.clone()).or_default().input += estimate::tokens(*count);
    }
    if hook.stop && !bytes.is_empty() {
        session.sink(&scope).add_turn(&scope.target());
    }
    cursor.offset = chunk.end;
    cursor.scope = scope.to_pairs();
    session.cursors.entries.insert(key, cursor);
    Ok(ESTIMATE_SOURCE)
}

fn warn_restarted(restarted: bool, path: &Path) {
    if restarted {
        eprintln!(
            "Aviso: a transcrição {} encolheu ou foi trocada; relida do início sem contar de novo as mensagens já vistas",
            path.display()
        );
    }
}

/// `agent-*.jsonl` de `<pasta da principal>/<nome sem extensão>/subagents/`, em ordem de nome.
fn subagent_transcripts(main: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(stem)) = (main.parent(), main.file_stem()) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir.join(stem).join("subagents")) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            name.starts_with("agent-") && name.ends_with(".jsonl")
        })
        .collect();
    paths.sort();
    paths
}

/// Junta os acúmulos da spec de etapas diferentes num só alvo: o arquivo e a trava são os mesmos.
fn join_spec_stages(pending: &mut Pending) {
    for (target, delta) in std::mem::take(&mut pending.deltas) {
        let target = match target {
            Target::Spec { spec, .. } => Target::Spec {
                spec,
                stage: String::new(),
            },
            other => other,
        };
        attribution::add_into(pending.deltas.entry(target).or_default(), &delta);
    }
}

/// Escopo inicial de uma transcrição: o do cursor na principal; no subagente, a tarefa do brief ou,
/// sem ID próprio, o escopo final da principal, que no preparo é só a spec (RF-08, RF-20, CB-06).
fn initial_scope(
    session: &Session,
    key: &str,
    events: &[Event],
    main_scope: Option<&ScopeState>,
) -> ScopeState {
    let saved = session.cursors.entries.get(key);
    let scope = saved.map(|cursor| ScopeState::from_pairs(&cursor.scope));
    let Some(main_scope) = main_scope else {
        return scope.unwrap_or_default();
    };
    let inherit = || task_prep::inherited(main_scope);
    match scope {
        Some(scope) if scope.inherited => inherit(),
        Some(scope) => scope,
        None => match attribution::brief_of(events, &session.ids) {
            Some((spec, task)) => attribution::pinned(&spec, &task),
            None => inherit(),
        },
    }
}

/// Lê as linhas novas de uma transcrição; devolve as chamadas novas e o escopo no fim. A principal
/// vem sem `main_scope`; o subagente recebe o escopo final dela.
fn process(
    session: &mut Session,
    path: &Path,
    main_scope: Option<&ScopeState>,
) -> Result<(usize, ScopeState)> {
    let key = path.to_string_lossy().into_owned();
    let mut cursor = session
        .cursors
        .entries
        .get(&key)
        .cloned()
        .unwrap_or_default();
    let chunk = read_from(path, cursor.offset)?;
    warn_restarted(chunk.restarted, path);
    let scope = initial_scope(session, &key, &chunk.events, main_scope);
    let prep = match main_scope {
        Some(_) if !scope.pinned => {
            task_prep::subagent_set(&cursor.scope, &chunk.events, &session.ids)
        }
        _ => Vec::new(),
    };
    let mut reading = Reading {
        scope,
        prep,
        main: main_scope.is_none(),
    };
    let new_calls = read_events(session, &mut cursor, &mut reading, &chunk.events);
    cursor.offset = chunk.end;
    cursor.scope = reading.scope.to_pairs();
    task_prep::write_set(&mut cursor.scope, &reading.prep);
    let excess = cursor.recent_ids.len().saturating_sub(RECENT_IDS_WINDOW);
    cursor.recent_ids.drain(..excess);
    session.cursors.entries.insert(key, cursor);
    Ok((new_calls, reading.scope))
}

/// Aplica os eventos ao escopo e às somas; devolve quantas chamadas novas foram somadas.
fn read_events(
    session: &mut Session,
    cursor: &mut Cursor,
    reading: &mut Reading,
    events: &[Event],
) -> usize {
    let mut new_calls = 0;
    for event in events {
        match event {
            Event::Command(command) => observe_command(session, cursor, reading, command),
            Event::Call(call) => {
                if add_call(session, cursor, reading, call) {
                    new_calls += 1;
                }
            }
            Event::Truncated => {
                let (sink, target) = session.place(reading);
                sink.add_truncated(&target);
            }
        }
    }
    new_calls
}

/// Segue o comando no escopo; o subagente de preparo não segue comandos, e o brief de detalhamento
/// na principal põe a tarefa na etapa de preparo (RF-21).
fn observe_command(session: &Session, cursor: &mut Cursor, reading: &mut Reading, command: &str) {
    if !reading.prep.is_empty() {
        return;
    }
    if reading.main && task_prep::is_detail_brief(command) {
        reading.scope.stage = Some(task_prep::PREP_STAGE.to_string());
    }
    if attribution::observe(&mut reading.scope, command, &session.ids) {
        cursor.last_at = None;
    }
}

/// Soma uma chamada ainda não vista; devolve `false` quando o ID já foi contado.
fn add_call(session: &mut Session, cursor: &mut Cursor, reading: &Reading, call: &Call) -> bool {
    let id = stored_id(&call.id);
    if cursor.recent_ids.contains(&id) {
        return false;
    }
    cursor.recent_ids.push(id);
    let config = session.config;
    let marked = task_prep::is_prep_call(&reading.scope, &reading.prep);
    let (pending, target) = session.place(reading);
    pending.add_call(&target, &call.usage, &config.weights);
    if marked {
        task_prep::mark(pending, &target, &call.usage, &config.weights);
    }
    pending.add_context(&target, call.usage.context(), reading.main);
    if let (Some(last), Some(at)) = (cursor.last_at, call.at) {
        if let Ok(seconds) = u64::try_from(at - last) {
            pending.add_interval(&target, seconds, config.active_gap_seconds);
        }
    }
    if call.at.is_some() {
        cursor.last_at = call.at;
    }
    true
}

fn stored_id(id: &str) -> String {
    let plain = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if plain {
        id.to_string()
    } else {
        sha256_hex(id.as_bytes())[..HASHED_ID_LEN].to_string()
    }
}
