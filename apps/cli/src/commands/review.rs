//! Comandos `review`: roteiro da revisão sem contexto de spec, plano e tarefa (SPEC-067).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use clap::Subcommand;

use crate::changes::{change_item, report};
use crate::commands::context::{is_blank_or_comment, is_map_item, map_item, map_key};
use crate::commands::loops::{self, Observation, Scope, Signal, Target};
use crate::harness::Harness;
use crate::models;
use crate::support::{config_get, markdown_table_rows, sha256_hex, utc_datetime};

const FLOWS: [&str; 3] = ["spec", "plan", "task"];
const MAX_ROUNDS: u32 = 5;
const DEFAULT_ROUNDS: u32 = 1;
const TASK_PARTS: [&str; 4] = [
    "execucao.md",
    "verificacao.md",
    "criterios.md",
    "tecnico.md",
];

const ROUTE_START: &str = "1. Leia os arquivos abaixo e o código que eles citam, por busca e trecho num arquivo com mais de 400 linhas.
2. Não edite nenhum arquivo.
";
const ROUTE_END: &str =
    "Aponte só o que causaria retrabalho na execução; estilo e preferência ficam de fora.";

const SPEC_LOOKUP: &str = "3. Procure: requisito com duas leituras, caso de teste que não prova o requisito, componente afetado com caminho errado ou faltando, critério de aceite que não se verifica, seções que se contradizem.";
const PLAN_LOOKUP: &str = "3. Procure: tarefa sem objetivo único, dependência que falta ou sobra, ID da spec sem tarefa, componente na tarefa errada, duas tarefas da mesma onda mudando o mesmo arquivo.";
const TASK_LOOKUP: &str = "3. Procure: caminho de \"Ler\" ou \"Mudar\" que não existe ou que falta, passo ambíguo ou que deixa decisão, comando da \"Verificação\" que não roda ou não prova o requisito, texto do Trecho que não aparece na saída do comando, Baseline que mede a entrega, critério sem comprovação. Entre tarefas, procure: mesmo arquivo criado por duas tarefas, passo que usa o resultado de outra tarefa sem depender dela, duas tarefas da mesma onda mudando o mesmo arquivo, nome ou contrato diferente para a mesma coisa, ID da spec que nenhuma tarefa cobre.";

const CONTEXT_INTRO: &str = "## Contexto\n\nLeia estas tarefas só para achar inconsistências com as revisadas; todo achado cita uma tarefa revisada.\n\n";
const DEFAULT_TABLE: &str =
    "| # | Local | Problema | Correção | Muda o escopo |\n|---|---|---|---|---|";
const TASK_TABLE: &str = "| # | Tarefa | Local | Problema | Correção | Muda o escopo |\n|---|---|---|---|---|---|\n\nUm achado entre tarefas cita todas as envolvidas na coluna Tarefa.";

const REVIEWS_FILE: &str = "reviews.yml";
const SEVERITIES: [&str; 3] = ["bloqueia", "recomenda", "observa"];
const DECISIONS: [&str; 3] = ["corrigir", "aceitar", "nova-tarefa"];
const REVIEWS_DIR: &str = "revisoes";
const NO_FINDINGS: &str = "Nenhum achado.";
const FINDINGS_HEADER: &str = "| # | Severidade | Onde | Problema | Sugestão |";
const NO_DECISION: &str = "-";
const DIFF_ROUTE: &str = "1. Revise só a diff abaixo com o olhar da persona; leia o código em volta por busca e trecho.
2. Não edite nenhum arquivo.
3. Severidade: `bloqueia` impede concluir a tarefa, `recomenda` deve ser corrigido sem impedir, `observa` é só registro.";
const MOMENTS: [&str; 2] = ["after_check", "before_done"];
const STAGES: [&str; 2] = ["approve-plan", "execute-task"];
const DEFAULT_LOAD_PERSONAS: &str = "load_personas:
  ui-ux-designer:
    quando: [\"*.html\", \"*.css\", \"*.scss\", \"*.tsx\", \"*.jsx\", \"*.vue\", \"*.svelte\"]
    etapas: [approve-plan, execute-task]
";

/// Persona que revisa a diff de uma tarefa (`diff_reviewers` de `config/reviews.yml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiffReviewer {
    pub name: String,
    pub quando: Vec<String>,
    pub momento: String,
    pub bloqueia: bool,
}

/// Persona carregada no detalhamento ou na execução (`load_personas` de `config/reviews.yml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LoadPersona {
    pub name: String,
    pub quando: Vec<String>,
    pub etapas: Vec<String>,
}

/// Os dois mapas de `config/reviews.yml`, na ordem do arquivo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ReviewMaps {
    pub diff_reviewers: Vec<DiffReviewer>,
    pub load_personas: Vec<LoadPersona>,
}

/// Um achado da revisão da diff, com a decisão do usuário quando houver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiffFinding {
    pub number: u32,
    pub severity: String,
    pub place: String,
    pub problem: String,
    pub suggestion: String,
    pub decision: Option<String>,
}

/// A última rodada da revisão da diff de uma persona, em `revisoes/<persona>.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiffReview {
    pub persona: String,
    pub round: u32,
    pub diff_hash: String,
    pub date: String,
    /// Rodadas seguidas sem queda dos achados bloqueia abertos (0 na primeira e depois de uma queda).
    pub stalled: u32,
    pub findings: Vec<DiffFinding>,
}

#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// Imprime o roteiro da revisão sem contexto: modelo, persona, o que procurar e os arquivos.
    Brief {
        /// Fluxo revisado: spec, plan, task ou diff.
        flow: String,
        spec_id: String,
        /// IDs das tarefas revisadas (no fluxo task; sem ID, todas) ou a tarefa do fluxo diff.
        task_ids: Vec<String>,
        /// Rodada da revisão, a partir de 1; acima do limite de review_rounds, a revisão termina.
        #[arg(long, value_name = "N", default_value_t = 1)]
        rodada: u32,
        /// Persona que revisa a diff (só no fluxo diff).
        #[arg(long)]
        persona: Option<String>,
    },
    /// Grava a tabela de achados da revisão da diff, lida da entrada padrão.
    Record {
        flow: String,
        spec_id: String,
        task_id: String,
        #[arg(long)]
        persona: String,
        #[arg(long, value_name = "N", default_value_t = 1)]
        rodada: u32,
    },
    /// Grava a decisão do usuário sobre um achado bloqueia da revisão da diff.
    Decide {
        flow: String,
        spec_id: String,
        task_id: String,
        #[arg(long)]
        persona: String,
        number: u32,
        decision: String,
        #[arg(long, default_value = "")]
        motivo: String,
    },
    /// Lista as personas de config/reviews.yml aplicáveis a uma tarefa pelos arquivos de "Mudar".
    Personas { spec_id: String, task_id: String },
}

pub fn run(command: ReviewCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        ReviewCommand::Brief {
            flow,
            spec_id,
            task_ids,
            rodada,
            persona,
        } => {
            if flow == "diff" {
                brief_diff(&harness, &spec_id, &task_ids, persona.as_deref(), rodada)
            } else if persona.is_some() {
                bail!("--persona só vale no fluxo diff")
            } else {
                brief(&harness, &flow, &spec_id, &task_ids, rodada)
            }
        }
        ReviewCommand::Record {
            flow,
            spec_id,
            task_id,
            persona,
            rodada,
        } => record_diff(&harness, &flow, &spec_id, &task_id, &persona, rodada),
        ReviewCommand::Decide {
            flow,
            spec_id,
            task_id,
            persona,
            number,
            decision,
            motivo,
        } => decide_diff(
            &harness, &flow, &spec_id, &task_id, &persona, number, &decision, &motivo,
        ),
        ReviewCommand::Personas { spec_id, task_id } => personas(&harness, &spec_id, &task_id),
    }
}

fn brief(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
    task_ids: &[String],
    round: u32,
) -> Result<()> {
    if !FLOWS.contains(&flow) {
        bail!("fluxo inválido: '{flow}'; use spec, plan, task ou diff");
    }
    if !enabled(harness, flow)? {
        println!("Revisão desligada para {flow}.");
        return Ok(());
    }
    if round == 0 {
        bail!("rodada inválida: {round}; use um número a partir de 1");
    }
    let limit = rounds(harness, flow)?;
    if round > limit {
        println!("Limite de {limit} rodada(s) de revisão para {flow} atingido.");
        return Ok(());
    }
    let task_ids = unique(task_ids);
    let (files, context) = files_of(harness, flow, spec_id, &task_ids)?;
    let info = models::for_profile(harness, "julgamento")?;
    if info.tool.is_none() {
        eprintln!("{}", models::tool_warning());
    }
    let persona = fs::read_to_string(harness.root.join("personas/revisor.md")).map_err(|_| {
        anyhow!(
            "persona 'revisor' não encontrada em {}",
            harness.root.display()
        )
    })?;
    let project_root = harness.root.parent().unwrap_or(&harness.root);
    let listing_of = |files: &[PathBuf]| -> String {
        files
            .iter()
            .map(|file| format!("- `{}`\n", relative(project_root, file)))
            .collect()
    };
    let mut listing = listing_of(&files);
    if !context.is_empty() {
        listing.push_str(&format!("\n{CONTEXT_INTRO}{}", listing_of(&context)));
    }
    let target = match (flow, task_ids.is_empty()) {
        ("task", true) => format!("{spec_id} (todas as tarefas)"),
        ("task", false) => format!("{spec_id} {}", task_ids.join(" ")),
        _ => spec_id.to_string(),
    };
    let table = if flow == "task" {
        TASK_TABLE
    } else {
        DEFAULT_TABLE
    };
    println!(
        "# Revisão de {flow} {target}\n\n## Modelo\n\n- Perfil: {}\n- Ferramenta: {}\n- Apelido de reserva: {}\n- Rodada: {round} de {limit}\n\n# Persona\n\n{}\n\n# Roteiro\n\n{ROUTE_START}{}\n{ROUTE_END}\n\n# Arquivos\n\n{listing}\n# Resposta\n\n{table}\n\nSem achados, responda só: Nenhum achado.",
        info.profile,
        info.tool.as_deref().unwrap_or("não configurada"),
        info.model,
        persona.trim_end(),
        lookup_of(flow),
    );
    Ok(())
}

fn lookup_of(flow: &str) -> &'static str {
    match flow {
        "spec" => SPEC_LOOKUP,
        "plan" => PLAN_LOOKUP,
        _ => TASK_LOOKUP,
    }
}

/// Ausente ou vazia vale 1; fora de 1 a 5 é recusado.
fn rounds(harness: &Harness, flow: &str) -> Result<u32> {
    let key = format!("review_rounds.{flow}");
    let Ok(value) = config_get(&harness.config_file("main.yml"), &key) else {
        return Ok(DEFAULT_ROUNDS);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(DEFAULT_ROUNDS);
    }
    match value.parse::<u32>() {
        Ok(number) if (1..=MAX_ROUNDS).contains(&number) => Ok(number),
        _ => bail!(
            "valor inválido em config/main.yml ({key}): '{value}'; use um número de 1 a {MAX_ROUNDS}"
        ),
    }
}

/// Ausente ou vazia: só a revisão de task fica ligada; true liga; false desliga; outro valor é recusado.
fn enabled(harness: &Harness, flow: &str) -> Result<bool> {
    let key = format!("review.{flow}");
    match config_get(&harness.config_file("main.yml"), &key) {
        Err(_) => Ok(flow == "task"),
        Ok(value) => match value.as_str() {
            "" => Ok(flow == "task"),
            "true" => Ok(true),
            "false" => Ok(false),
            other => {
                bail!("valor inválido em config/main.yml ({key}): '{other}'; use true ou false")
            }
        },
    }
}

fn unique(ids: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for id in ids {
        if !seen.contains(id) {
            seen.push(id.clone());
        }
    }
    seen
}

/// Devolve os arquivos revisados e os de contexto (só no fluxo task com tarefas indicadas).
fn files_of(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
    task_ids: &[String],
) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    match flow {
        "spec" => Ok((vec![spec_file(harness, spec_id)?], Vec::new())),
        "plan" => {
            let plan = existing(
                harness.path("plans")?.join(format!("{spec_id}.md")),
                &format!("o plano da {spec_id}"),
            )?;
            Ok((vec![plan, spec_file(harness, spec_id)?], Vec::new()))
        }
        _ => {
            let all = task_ids_of(harness, spec_id)?;
            let reviewed_ids = if task_ids.is_empty() { &all } else { task_ids };
            let mut reviewed = Vec::new();
            for id in reviewed_ids {
                reviewed.extend(task_files(harness, spec_id, id)?);
            }
            reviewed.push(spec_file(harness, spec_id)?);
            let mut context = Vec::new();
            if !task_ids.is_empty() {
                for id in all.iter().filter(|id| !task_ids.contains(id)) {
                    context.extend(task_files(harness, spec_id, id)?);
                }
            }
            Ok((reviewed, context))
        }
    }
}

fn task_ids_of(harness: &Harness, spec_id: &str) -> Result<Vec<String>> {
    let dir = harness.path("tasks")?.join(spec_id);
    let prefix = config_get(&harness.config_file("tasks.yml"), "id.prefix")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "TASK".to_string());
    let start = format!("{prefix}-");
    let mut ids: Vec<String> = fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with(&start))
                .map(|name| name.strip_suffix(".md").unwrap_or(&name).to_string())
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        bail!("a {spec_id} não tem tarefas: {}", dir.display());
    }
    ids.sort();
    Ok(ids)
}

fn spec_file(harness: &Harness, spec_id: &str) -> Result<PathBuf> {
    let dir = harness.path("specs")?.join("refined");
    let prefix = format!("{spec_id}-");
    let found = fs::read_dir(&dir).ok().and_then(|entries| {
        let mut names: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension().is_some_and(|ext| ext == "md")
                    && path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
            })
            .collect();
        names.sort();
        names.into_iter().next()
    });
    found.ok_or_else(|| {
        anyhow!(
            "a spec {spec_id} não foi encontrada: {}/{prefix}*.md",
            dir.display()
        )
    })
}

fn task_files(harness: &Harness, spec_id: &str, task_id: &str) -> Result<Vec<PathBuf>> {
    let dir = harness.path("tasks")?.join(spec_id);
    let folder = dir.join(task_id);
    if folder.is_dir() {
        return TASK_PARTS
            .iter()
            .map(|part| existing(folder.join(part), &format!("a tarefa {task_id}")))
            .collect();
    }
    Ok(vec![existing(
        dir.join(format!("{task_id}.md")),
        &format!("a tarefa {task_id}"),
    )?])
}

fn existing(path: PathBuf, what: &str) -> Result<PathBuf> {
    if path.is_file() {
        Ok(path)
    } else {
        bail!("{what} não foi encontrada: {}", path.display())
    }
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .display()
        .to_string()
}

type MapEntry = (String, String, Vec<(String, Vec<String>)>);

/// Lê os mapas de dois níveis de `config/reviews.yml`: (mapa, persona, campos).
fn parse_maps(text: &str) -> Result<Vec<MapEntry>> {
    let mut entries: Vec<MapEntry> = Vec::new();
    let mut map: Option<String> = None;
    let mut persona_indent: Option<usize> = None;
    for line in text.lines().filter(|line| !is_blank_or_comment(line)) {
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        if indent == 0 {
            map = Some(map_key(line).to_string());
            persona_indent = None;
            continue;
        }
        let Some(current_map) = map.clone() else {
            bail!(
                "linha fora de um mapa em config/{REVIEWS_FILE}: '{}'",
                line.trim()
            );
        };
        if is_map_item(line) {
            let item = map_item(line);
            match entries.last_mut().and_then(|entry| entry.2.last_mut()) {
                Some(field) if persona_indent.is_some_and(|level| indent > level) => {
                    field.1.push(item)
                }
                _ => bail!(
                    "item fora de um campo em config/{REVIEWS_FILE}: '{}'",
                    line.trim()
                ),
            }
            continue;
        }
        let is_field = persona_indent.is_some_and(|level| indent > level);
        if !is_field {
            let content = strip_value_comment(line.trim());
            if !content.ends_with(':') {
                bail!(
                    "persona sem campos em config/{REVIEWS_FILE} ({current_map}): '{}'",
                    line.trim()
                );
            }
            persona_indent = Some(indent);
            entries.push((current_map, map_key(line.trim()).to_string(), Vec::new()));
            continue;
        }
        let trimmed = line.trim();
        let key = map_key(trimmed).to_string();
        let value = trimmed
            .split_once(':')
            .map(|(_, value)| strip_value_comment(value.trim()))
            .unwrap_or("");
        let values = parse_value(value);
        if let Some(entry) = entries.last_mut() {
            entry.2.push((key, values));
        }
    }
    Ok(entries)
}

fn strip_value_comment(value: &str) -> &str {
    let mut in_quote: Option<char> = None;
    let mut previous = ' ';
    for (index, ch) in value.char_indices() {
        match in_quote {
            Some(quote) if ch == quote => in_quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => in_quote = Some(ch),
            None if ch == '#' && (previous == ' ' || previous == '\t') => {
                return value[..index].trim_end();
            }
            None => {}
        }
        previous = ch;
    }
    value.trim_end()
}

fn unquote_value(value: &str) -> String {
    let value = value.trim();
    let quoted = value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')));
    if quoted {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn parse_value(value: &str) -> Vec<String> {
    if value.is_empty() {
        return Vec::new();
    }
    match value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(inner) => inner
            .split(',')
            .map(unquote_value)
            .filter(|item| !item.is_empty())
            .collect(),
        None => vec![unquote_value(value)],
    }
}

/// Mapas de `config/reviews.yml`; sem o arquivo ou sem `load_personas`, vale o UI/UX padrão.
pub(crate) fn review_maps(harness: &Harness) -> Result<ReviewMaps> {
    let path = harness.config_file(REVIEWS_FILE);
    let text = if path.is_file() {
        fs::read_to_string(&path)
            .map_err(|error| anyhow!("não foi possível ler {}: {error}", path.display()))?
    } else {
        String::new()
    };
    let mut entries = parse_maps(&text)?;
    if !entries.iter().any(|(map, _, _)| map == "load_personas") {
        entries.extend(parse_maps(DEFAULT_LOAD_PERSONAS)?);
    }
    let mut maps = ReviewMaps::default();
    for (map, name, fields) in entries {
        let field = |key: &str| {
            fields
                .iter()
                .rev()
                .find(|(field, _)| field == key)
                .map(|(_, values)| values.clone())
        };
        let invalid = |key: &str, value: &str, options: &str| {
            anyhow!(
                "valor inválido em config/{REVIEWS_FILE} ({map}.{name}.{key}): '{value}'; use {options}"
            )
        };
        let quando = field("quando").unwrap_or_default();
        if !matches!(map.as_str(), "diff_reviewers" | "load_personas") {
            continue;
        }
        if quando.is_empty() {
            bail!("falta quando em config/{REVIEWS_FILE} ({map}.{name})");
        }
        if map == "diff_reviewers" {
            let momento = match field("momento").and_then(|values| values.into_iter().next()) {
                None => MOMENTS[0].to_string(),
                Some(value) if MOMENTS.contains(&value.as_str()) => value,
                Some(value) => {
                    return Err(invalid("momento", &value, "after_check ou before_done"))
                }
            };
            let bloqueia = match field("bloqueia").and_then(|values| values.into_iter().next()) {
                None => false,
                Some(value) => match value.as_str() {
                    "true" => true,
                    "false" => false,
                    _ => return Err(invalid("bloqueia", &value, "true ou false")),
                },
            };
            maps.diff_reviewers.push(DiffReviewer {
                name,
                quando,
                momento,
                bloqueia,
            });
        } else {
            let etapas = match field("etapas") {
                None => STAGES.iter().map(|stage| stage.to_string()).collect(),
                Some(values) => {
                    if let Some(value) = values
                        .iter()
                        .find(|value| !STAGES.contains(&value.as_str()))
                    {
                        return Err(invalid("etapas", value, "approve-plan ou execute-task"));
                    }
                    values
                }
            };
            maps.load_personas.push(LoadPersona {
                name,
                quando,
                etapas,
            });
        }
    }
    Ok(maps)
}

/// Casa um padrão com `*` e `?`: sem `/`, com o nome do arquivo; com `/`, com o caminho inteiro.
pub(crate) fn pattern_matches(pattern: &str, path: &str) -> bool {
    let target = if pattern.contains('/') {
        path
    } else {
        path.rsplit('/').next().unwrap_or(path)
    };
    glob_matches(
        &pattern.chars().collect::<Vec<_>>(),
        &target.chars().collect::<Vec<_>>(),
    )
}

fn glob_matches(pattern: &[char], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if let Some((star_p, star_t)) = star {
            p = star_p + 1;
            t = star_t + 1;
            star = Some((star_p, star_t + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|ch| *ch == '*')
}

/// A persona existe em `personas/<nome>.md` ou em `personas/custom/<nome>.md`.
pub(crate) fn persona_exists(harness: &Harness, name: &str) -> bool {
    let dir = harness.root.join("personas");
    let file = format!("{name}.md");
    dir.join(&file).is_file() || dir.join("custom").join(&file).is_file()
}

/// Caminhos da subseção `### Mudar` da execução da tarefa.
pub(crate) fn change_paths_of(
    harness: &Harness,
    spec_id: &str,
    task_id: &str,
) -> Result<Vec<String>> {
    let dir = harness.path("tasks")?.join(spec_id);
    let candidates = [
        dir.join(task_id).join("execucao.md"),
        dir.join(format!("{task_id}.md")),
    ];
    let Some(file) = candidates.iter().find(|path| path.is_file()) else {
        bail!(
            "a tarefa {task_id} não foi encontrada: {}",
            dir.join(task_id).display()
        );
    };
    let text = fs::read_to_string(file)
        .map_err(|error| anyhow!("não foi possível ler {}: {error}", file.display()))?;
    let mut inside = false;
    let mut paths = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            inside = line.trim_end() == "### Mudar";
            continue;
        }
        if inside {
            if let Some((_, path)) = change_item(line) {
                paths.push(path);
            }
        }
    }
    Ok(paths)
}

pub(crate) fn matching(patterns: &[String], paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| {
            patterns
                .iter()
                .any(|pattern| pattern_matches(pattern, path))
        })
        .cloned()
        .collect()
}

fn backticked(paths: &[String]) -> String {
    paths
        .iter()
        .map(|path| format!("`{path}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn personas(harness: &Harness, spec_id: &str, task_id: &str) -> Result<()> {
    let maps = review_maps(harness)?;
    if let Some(missing) = maps
        .diff_reviewers
        .iter()
        .find(|reviewer| !persona_exists(harness, &reviewer.name))
    {
        bail!(
            "persona '{}' de diff_reviewers não encontrada em personas/ nem em personas/custom/",
            missing.name
        );
    }
    let paths = change_paths_of(harness, spec_id, task_id)?;
    let mut rows = Vec::new();
    for reviewer in &maps.diff_reviewers {
        let files = matching(&reviewer.quando, &paths);
        if !files.is_empty() {
            let blocks = if reviewer.bloqueia { "sim" } else { "não" };
            rows.push(format!(
                "| {} | diff_reviewers | {} | {blocks} | {} |",
                reviewer.name,
                reviewer.momento,
                backticked(&files)
            ));
        }
    }
    for persona in &maps.load_personas {
        let files = matching(&persona.quando, &paths);
        if !files.is_empty() {
            rows.push(format!(
                "| {} | load_personas | {} | - | {} |",
                persona.name,
                persona.etapas.join(", "),
                backticked(&files)
            ));
        }
    }
    if rows.is_empty() {
        println!("Nenhuma persona aplicável à {task_id}.");
        return Ok(());
    }
    println!("### Personas da {task_id}\n");
    println!("| Persona | Mapa | Momento ou etapas | Bloqueia | Arquivos |");
    println!("|---|---|---|---|---|");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

/// Pasta da tarefa; a tarefa no arquivo único antigo é recusada.
fn task_folder(harness: &Harness, spec_id: &str, task_id: &str) -> Result<PathBuf> {
    let dir = harness.path("tasks")?.join(spec_id);
    let folder = dir.join(task_id);
    if !folder.is_dir() && dir.join(format!("{task_id}.md")).is_file() {
        bail!(
            "a {task_id} está no formato antigo de arquivo único; rode vostok task migrate {spec_id} antes"
        );
    }
    Ok(folder)
}

/// `.env` e `.env.*` ficam fora da diff revisada, menos `.env.example`.
fn is_env_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == ".env" || (name.starts_with(".env.") && name != ".env.example")
}

/// Diff da tarefa em texto, sem a pasta de trabalho do harness nem `.env`, e o hash desse texto.
pub(crate) fn task_diff(
    harness: &Harness,
    spec_id: &str,
    task_id: &str,
) -> Result<(String, String)> {
    task_folder(harness, spec_id, task_id)?;
    let changes = report(harness, spec_id, task_id)?;
    if let Some(reason) = changes["reason"].as_str() {
        if ["nao_iniciada", "sem_base"].contains(&reason) {
            bail!(
                "a {task_id} não tem baseline_commit; a revisão da diff roda depois do vostok task baseline"
            );
        }
    }
    let mut text = String::new();
    for file in changes["files"].as_array().into_iter().flatten() {
        let path = file["path"].as_str().unwrap_or_default();
        if is_env_file(path) {
            continue;
        }
        let hunks: Vec<&str> = file["hunks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|hunk| hunk.as_str())
            .collect();
        text.push_str(&format!(
            "### `{path}` ({}, +{} -{})\n\n```diff\n{}\n```\n\n",
            file["action"].as_str().unwrap_or_default(),
            file["added"].as_u64().unwrap_or(0),
            file["removed"].as_u64().unwrap_or(0),
            hunks.join("\n").trim_end_matches('\n'),
        ));
    }
    let hash = sha256_hex(text.as_bytes());
    Ok((text, hash))
}

/// Células de uma linha de tabela, divididas só nos `|` sem `\` antes e com o escape `\|` desfeito.
pub(crate) fn finding_cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = match row.strip_suffix('|') {
        Some(rest) if !rest.ends_with('\\') => rest,
        _ => row,
    };
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = row.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek() == Some(&'|') => {
                current.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut current).trim().to_string()),
            _ => current.push(ch),
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn review_file(folder: &Path, persona: &str) -> PathBuf {
    folder.join(REVIEWS_DIR).join(format!("{persona}.md"))
}

fn read_review(path: &Path) -> Result<DiffReview> {
    let text = fs::read_to_string(path)
        .map_err(|error| anyhow!("não foi possível ler {}: {error}", path.display()))?;
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut body = text.as_str();
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some((front, after)) = rest.split_once("\n---") {
            for line in front.lines() {
                if let Some((key, value)) = line.split_once(':') {
                    fields.push((key.trim().to_string(), value.trim().to_string()));
                }
            }
            body = after;
        }
    }
    let field = |key: &str| {
        fields
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let persona = Some(field("persona"))
        .filter(|name| !name.is_empty())
        .unwrap_or(stem);
    let findings = markdown_table_rows(body)
        .iter()
        .map(|row| finding_cells(row))
        .filter(|cells| cells.len() >= 5)
        .filter_map(|cells| {
            Some(DiffFinding {
                number: cells[0].parse().ok()?,
                severity: cells[1].clone(),
                place: cells[2].clone(),
                problem: cells[3].clone(),
                suggestion: cells[4].clone(),
                decision: cells
                    .get(5)
                    .filter(|cell| !cell.is_empty() && cell.as_str() != NO_DECISION)
                    .cloned(),
            })
        })
        .collect();
    Ok(DiffReview {
        persona,
        round: field("rodada").parse().unwrap_or(0),
        diff_hash: field("diff_hash"),
        date: field("data"),
        stalled: field("sem_progresso").parse().unwrap_or(0),
        findings,
    })
}

/// Revisões da diff da tarefa, de `revisoes/*.md`, em ordem de nome; sem a pasta, nenhuma.
pub(crate) fn diff_reviews(task_folder: &Path) -> Result<Vec<DiffReview>> {
    let Ok(entries) = fs::read_dir(task_folder.join(REVIEWS_DIR)) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    files.iter().map(|path| read_review(path)).collect()
}

fn write_review(path: &Path, review: &DiffReview) -> Result<()> {
    let mut text = format!(
        "---\npersona: {}\nrodada: {}\ndiff_hash: {}\ndata: {}\nsem_progresso: {}\n---\n\n# Revisão da diff: {}\n\n",
        review.persona, review.round, review.diff_hash, review.date, review.stalled, review.persona
    );
    if review.findings.is_empty() {
        text.push_str(&format!("{NO_FINDINGS}\n"));
    } else {
        text.push_str("| # | Severidade | Onde | Problema | Sugestão | Decisão |\n|---|---|---|---|---|---|\n");
        for finding in &review.findings {
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                finding.number,
                escape_cell(&finding.severity),
                escape_cell(&finding.place),
                escape_cell(&finding.problem),
                escape_cell(&finding.suggestion),
                escape_cell(finding.decision.as_deref().unwrap_or(NO_DECISION)),
            ));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| anyhow!("não foi possível criar {}: {error}", parent.display()))?;
    }
    fs::write(path, text)
        .map_err(|error| anyhow!("não foi possível gravar {}: {error}", path.display()))
}

fn persona_text(harness: &Harness, name: &str) -> Result<String> {
    let dir = harness.root.join("personas");
    let file = format!("{name}.md");
    [dir.join(&file), dir.join("custom").join(&file)]
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
        .ok_or_else(|| {
            anyhow!("persona '{name}' não encontrada em personas/ nem em personas/custom/")
        })
}

fn check_persona(harness: &Harness, persona: &str) -> Result<()> {
    if !persona_exists(harness, persona) {
        bail!("persona '{persona}' não encontrada em personas/ nem em personas/custom/");
    }
    Ok(())
}

fn check_diff_flow(flow: &str) -> Result<()> {
    if flow != "diff" {
        bail!("fluxo inválido: '{flow}'; use diff");
    }
    Ok(())
}

fn brief_diff(
    harness: &Harness,
    spec_id: &str,
    task_ids: &[String],
    persona: Option<&str>,
    round: u32,
) -> Result<()> {
    let Some(persona) = persona else {
        bail!("informe a persona com --persona");
    };
    let [task_id] = task_ids else {
        bail!("a revisão da diff pede uma tarefa: vostok review brief diff <SPEC_ID> <TASK_ID> --persona <nome>");
    };
    if round == 0 {
        bail!("rodada inválida: {round}; use um número a partir de 1");
    }
    check_persona(harness, persona)?;
    let limit = rounds(harness, "task")?;
    if round > limit {
        println!("Limite de {limit} rodada(s) de revisão da diff para {persona} atingido.");
        return Ok(());
    }
    let (diff, hash) = task_diff(harness, spec_id, task_id)?;
    if diff.is_empty() {
        println!("A diff da {task_id} está vazia desde o baseline; nada a revisar.");
        return Ok(());
    }
    if round > 1 {
        let reviews = diff_reviews(&task_folder(harness, spec_id, task_id)?)?;
        let previous = reviews.iter().find(|review| review.persona == persona);
        if let Some(previous) = previous.filter(|review| review.diff_hash == hash) {
            println!(
                "A diff da {task_id} não mudou desde a rodada {} de {persona}; nada a revisar.",
                previous.round
            );
            return Ok(());
        }
    }
    let changes: String = change_paths_of(harness, spec_id, task_id)?
        .iter()
        .map(|path| format!("- `{path}`\n"))
        .collect();
    println!(
        "# Revisão da diff de {persona} na {spec_id} {task_id}\n\n## Rodada\n\n- Rodada: {round} de {limit}\n- Hash da diff: {hash}\n\n# Persona\n\n{}\n\n# Roteiro\n\n{DIFF_ROUTE}\n\n# Arquivos de \"Mudar\"\n\n{changes}\n# Diff\n\n{diff}# Resposta\n\n{FINDINGS_HEADER}\n|---|---|---|---|---|\n\nSem achados, responda só: {NO_FINDINGS}",
        persona_text(harness, persona)?.trim_end(),
    );
    Ok(())
}

/// Achados da resposta do revisor; recusa a linha inválida sem gravar nada.
fn parse_findings(input: &str) -> Result<Vec<DiffFinding>> {
    if input.trim() == NO_FINDINGS {
        return Ok(Vec::new());
    }
    let mut lines = input.lines().map(str::trim);
    if !lines.any(|line| line == FINDINGS_HEADER) {
        bail!("a entrada não traz a tabela de achados nem '{NO_FINDINGS}'");
    }
    let mut findings = Vec::new();
    for line in lines.skip_while(|line| line.starts_with("|---")) {
        if !line.starts_with('|') {
            break;
        }
        let index = findings.len() + 1;
        let cells = finding_cells(line);
        if cells.len() < 5 {
            bail!("a linha {index} da tabela de achados não tem as cinco colunas");
        }
        let number = cells[0]
            .parse()
            .map_err(|_| anyhow!("número inválido na linha {index}: '{}'", cells[0]))?;
        if !SEVERITIES.contains(&cells[1].as_str()) {
            bail!(
                "severidade inválida na linha {index}: '{}'; use bloqueia, recomenda ou observa",
                cells[1]
            );
        }
        findings.push(DiffFinding {
            number,
            severity: cells[1].clone(),
            place: cells[2].clone(),
            problem: cells[3].clone(),
            suggestion: cells[4].clone(),
            decision: None,
        });
    }
    Ok(findings)
}

fn open_blockers(findings: &[DiffFinding]) -> usize {
    findings
        .iter()
        .filter(|finding| finding.severity == "bloqueia")
        .filter(|finding| {
            finding
                .decision
                .as_deref()
                .unwrap_or("corrigir")
                .starts_with("corrigir")
        })
        .count()
}

fn stalled_rounds(previous: Option<&DiffReview>, round: u32, open: usize) -> u32 {
    match previous {
        Some(previous)
            if round > previous.round && open > 0 && open >= open_blockers(&previous.findings) =>
        {
            previous.stalled + 1
        }
        _ => 0,
    }
}

fn stalled_observation(
    flow: &str,
    task_id: &str,
    persona: &str,
    open: usize,
    stalled: u32,
) -> Observation {
    Observation {
        signal: Signal::StalledRound,
        target: Target::Gate(format!("revisão {flow}")),
        signature: loops::signature(&[task_id, persona]),
        count: stalled + 1,
        detail: format!(
            "{task_id} com {persona}: {open} bloqueia abertos em {} rodadas seguidas",
            stalled + 1
        ),
    }
}

fn record_diff(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
    task_id: &str,
    persona: &str,
    round: u32,
) -> Result<()> {
    check_diff_flow(flow)?;
    check_persona(harness, persona)?;
    let limit = rounds(harness, "task")?;
    if round == 0 || round > limit {
        bail!("rodada {round} fora do limite de 1 a {limit} (review_rounds.task)");
    }
    let folder = task_folder(harness, spec_id, task_id)?;
    let mut input = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)
        .map_err(|error| anyhow!("não foi possível ler a entrada padrão: {error}"))?;
    let findings = parse_findings(&input)?;
    let (_, hash) = task_diff(harness, spec_id, task_id)?;
    let file = review_file(&folder, persona);
    let previous = file.is_file().then(|| read_review(&file).ok()).flatten();
    let open = open_blockers(&findings);
    let stalled = stalled_rounds(previous.as_ref(), round, open);
    let count = |severity: &str| findings.iter().filter(|f| f.severity == severity).count();
    let summary = format!(
        "{} bloqueia, {} recomenda, {} observa",
        count("bloqueia"),
        count("recomenda"),
        count("observa")
    );
    write_review(
        &file,
        &DiffReview {
            persona: persona.to_string(),
            round,
            diff_hash: hash,
            date: utc_datetime(),
            stalled,
            findings,
        },
    )?;
    let project_root = harness.root.parent().unwrap_or(&harness.root);
    println!(
        "Revisão de {persona} gravada em {}: {summary}.",
        relative(project_root, &file)
    );
    let scope = Scope::Spec(spec_id.to_string());
    let voltas: Vec<loops::Loop> = if stalled > 0 {
        loops::observe(
            harness,
            &scope,
            stalled_observation(flow, task_id, persona, open, stalled),
        )
        .into_iter()
        .collect()
    } else {
        Vec::new()
    };
    print!("{}", loops::block_for(harness, &scope, &voltas));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn decide_diff(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
    task_id: &str,
    persona: &str,
    number: u32,
    decision: &str,
    reason: &str,
) -> Result<()> {
    check_diff_flow(flow)?;
    if !DECISIONS.contains(&decision) {
        bail!("decisão inválida: '{decision}'; use corrigir, aceitar ou nova-tarefa");
    }
    if reason.trim().is_empty() || reason.contains('\n') {
        bail!("informe o motivo com --motivo");
    }
    let file = review_file(&task_folder(harness, spec_id, task_id)?, persona);
    if !file.is_file() {
        bail!(
            "a {task_id} não tem revisão de {persona}: {}",
            file.display()
        );
    }
    let mut review = read_review(&file)?;
    let Some(finding) = review.findings.iter_mut().find(|f| f.number == number) else {
        bail!("o achado {number} não existe em {REVIEWS_DIR}/{persona}.md");
    };
    if finding.severity != "bloqueia" {
        bail!(
            "o achado {number} é '{}'; só achados bloqueia recebem decisão",
            finding.severity
        );
    }
    finding.decision = Some(format!("{decision}: {}", reason.trim()));
    write_review(&file, &review)?;
    println!("Decisão do achado {number} de {persona} gravada: {decision}.");
    Ok(())
}
