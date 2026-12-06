//! Comandos `spec`: specs: criação, refinamento, ajuste e aprovação.
//! Reproduzem `create-new-spec.sh`, `list-specs.sh`, `create-refined-spec.sh`, `adjust-spec.sh` e
//! `approve-spec.sh`, com as mesmas mensagens, recusas e códigos de saída (SPEC-005, RN-03).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Result};
use clap::Subcommand;

use crate::changes;
use crate::commands::loops::{self, Counters, Loop, Observation, Scope, Signal, Target};
use crate::commands::task::{task_entries, TaskDoc};
use crate::commands::{plan, project, review};
use crate::harness::Harness;
use crate::support::{
    clean_title, config_block, config_get, config_list, config_set, exit_failure, frontmatter_get,
    frontmatter_lines, frontmatter_set, markdown_cell, markdown_section, markdown_table_rows,
    render, sha256_hex, slugify, template_leftovers, yaml_escape, yaml_unescape,
};

const REFINE_USAGE: &str =
    "Uso: vostok spec refine <SPEC_ID> <tipo> | vostok spec validate <SPEC_ID> | vostok spec mark-refined <SPEC_ID>";
const ADJUST_USAGE: &str =
    "Uso: vostok spec adjust record-manual <SPEC_ID> | validate <SPEC_ID> | record <SPEC_ID> \"resumo\" [--ids ID,ID...]";
const COMPONENT_ACTIONS: &str = "criar alterar remover";

#[derive(Debug, Subcommand)]
pub enum SpecCommand {
    /// Cria uma spec em rascunho.
    New { title: Option<String> },
    /// Lista as specs, opcionalmente filtradas por status.
    List { status: Option<String> },
    /// Cancela a spec, de draft a planned, com o motivo, e a arquiva sem documentos.
    Cancel {
        spec_id: String,
        /// Por que a spec foi cancelada; obrigatório.
        #[arg(long, allow_hyphen_values = true)]
        motivo: Option<String>,
        /// Lista os arquivos das tarefas da spec com mudança sem commit, sem mudar nada.
        #[arg(long)]
        rollback: bool,
        /// Com --rollback, aplica o rollback listado.
        #[arg(long, requires = "rollback")]
        confirmar: bool,
    },
    /// Cria a spec refinada com as seções do tipo.
    Refine {
        #[arg(allow_hyphen_values = true)]
        spec_id: Option<String>,
        kind: Option<String>,
    },
    /// Valida a spec refinada.
    Validate { spec_id: String },
    /// Grava o hash da refinada e marca o rascunho como refinado.
    MarkRefined { spec_id: String },
    /// Ajustes de uma spec refinada.
    #[command(subcommand)]
    Adjust(AdjustCommand),
    /// Aprovação de uma spec refinada.
    #[command(subcommand)]
    Approve(ApproveCommand),
    /// Aval de condução autônoma de uma spec, que vale só para ela.
    #[command(subcommand)]
    Autonomy(AutonomyCommand),
}

#[derive(Debug, Subcommand)]
pub enum AutonomyCommand {
    /// Dá o aval à spec, do status atual até `--ate`, com as palavras do usuário.
    Grant {
        spec_id: String,
        /// Status em que o aval termina (de refined a implemented).
        #[arg(long)]
        ate: String,
        /// Palavras do usuário que deram o aval.
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
    /// Revoga o aval, mantendo o bloco com a data e o motivo.
    Revoke {
        spec_id: String,
        /// Palavras do usuário que revogaram o aval.
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
    /// Mostra o aval; sai com 0 só quando ele está ativo para esta spec.
    Status { spec_id: String },
    /// Mostra o próximo portão da spec sob o aval; sai com 1 e o motivo quando não há passo a dar sozinho.
    Next { spec_id: String },
}

#[derive(Debug, Subcommand)]
pub enum AdjustCommand {
    /// Registra edições feitas à mão.
    RecordManual { spec_id: String },
    /// Valida, sem alterar nada.
    Validate { spec_id: String },
    /// Registra o ajuste no histórico.
    Record {
        spec_id: String,
        summary: Option<String>,
        /// IDs da spec mudados pelo ajuste, separados por vírgula.
        #[arg(long, value_name = "ID[,ID...]", allow_hyphen_values = true)]
        ids: Option<String>,
        /// Ajuste aplicado a partir da revisão (origem revisor).
        #[arg(long)]
        revisor: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ApproveCommand {
    /// Lista os impedimentos, sem alterar nada.
    Validate { spec_id: String },
    /// Aprova a spec.
    Approve { spec_id: String },
}

pub fn run(command: SpecCommand) -> Result<()> {
    let specs = Specs {
        harness: Harness::from_current_dir()?,
    };
    match command {
        SpecCommand::New { title } => create_new(&specs, title.unwrap_or_default()),
        SpecCommand::List { status } => list(&specs, status.as_deref()),
        SpecCommand::Cancel {
            spec_id,
            motivo,
            rollback,
            confirmar,
        } => {
            if rollback {
                cancel_rollback(&specs, &spec_id, confirmar)
            } else {
                cancel(&specs, &spec_id, motivo.as_deref())
            }
        }
        SpecCommand::Refine { spec_id, kind } => refine(&specs, spec_id, kind),
        SpecCommand::Validate { spec_id } => validate_refined(&specs, &spec_id),
        SpecCommand::MarkRefined { spec_id } => mark_refined(&specs, &spec_id),
        SpecCommand::Adjust(AdjustCommand::RecordManual { spec_id }) => {
            record_manual(&specs, &spec_id)
        }
        SpecCommand::Adjust(AdjustCommand::Validate { spec_id }) => {
            validate_adjustable(&specs, &spec_id)
        }
        SpecCommand::Adjust(AdjustCommand::Record {
            spec_id,
            summary,
            ids,
            revisor,
        }) => match summary {
            Some(summary) => record(&specs, &spec_id, &summary, ids.as_deref(), revisor),
            None => bail!("{ADJUST_USAGE}"),
        },
        SpecCommand::Approve(ApproveCommand::Validate { spec_id }) => {
            validate_approval(&specs, &spec_id)
        }
        SpecCommand::Approve(ApproveCommand::Approve { spec_id }) => approve(&specs, &spec_id),
        SpecCommand::Autonomy(AutonomyCommand::Grant {
            spec_id,
            ate,
            motivo,
        }) => autonomy_grant(&specs, &spec_id, &ate, &motivo),
        SpecCommand::Autonomy(AutonomyCommand::Revoke { spec_id, motivo }) => {
            autonomy_revoke(&specs, &spec_id, &motivo)
        }
        SpecCommand::Autonomy(AutonomyCommand::Status { spec_id }) => {
            autonomy_status(&specs, &spec_id)
        }
        SpecCommand::Autonomy(AutonomyCommand::Next { spec_id }) => autonomy_next(&specs, &spec_id),
    }
}

/// Caminhos e configurações das specs, lidos de `config/main.yml` e `config/specs.yml`.
struct Specs {
    harness: Harness,
}

impl Specs {
    fn config(&self) -> PathBuf {
        self.harness.config_file("specs.yml")
    }

    fn setting(&self, key: &str) -> Result<String> {
        config_get(&self.config(), key)
    }

    fn setting_block(&self, key: &str) -> Result<String> {
        config_block(&self.config(), key)
    }

    fn status(&self, name: &str) -> Result<String> {
        self.setting(&format!("status.{name}"))
    }

    fn dir(&self) -> Result<PathBuf> {
        self.harness.path("specs")
    }

    fn draft_dir(&self) -> Result<PathBuf> {
        Ok(self.dir()?.join(self.setting("draft_dir")?))
    }

    fn refined_dir(&self) -> Result<PathBuf> {
        Ok(self.dir()?.join(self.setting("refined_dir")?))
    }

    fn templates_dir(&self) -> Result<PathBuf> {
        self.harness.path("templates")
    }

    fn section_template(&self, section: &str) -> Result<PathBuf> {
        Ok(self
            .templates_dir()?
            .join(self.setting("sections_dir")?)
            .join(format!("{section}.md")))
    }

    /// Título da seção, lido da primeira linha do template (`## Título`).
    fn section_heading(&self, section: &str) -> Result<String> {
        let content = fs::read_to_string(self.section_template(section)?).unwrap_or_default();
        let first = content.split('\n').next().unwrap_or_default();
        Ok(first.strip_prefix("## ").unwrap_or(first).to_string())
    }

    fn history_heading(&self) -> Result<String> {
        self.section_heading(&self.setting("adjustment_history_section")?)
    }

    /// Diretório do projeto (`paths.root`), normalizado como o `cd ... && pwd` dos scripts.
    fn project_root(&self) -> Result<PathBuf> {
        Ok(normalize_lexically(&self.harness.path("root")?))
    }
}

// --- new ---

fn create_new(specs: &Specs, title: String) -> Result<()> {
    let title = if title.is_empty() && io::stdin().is_terminal() {
        prompt("Título da spec: ")?
    } else {
        title
    };
    let title = match clean_title(&title) {
        Ok(title) => title,
        Err(error) => {
            eprintln!("{error}");
            bail!("título inválido. Uso: vostok spec new \"Título da spec\"");
        }
    };
    let slug = slugify(&title);
    if slug.is_empty() {
        bail!("o título precisa ter ao menos uma letra ou número");
    }

    let config = specs.config();
    let sequences = specs.harness.config_file("sequences.yml");
    let prefix = specs.setting("id.prefix")?;
    let digits = specs.setting("id.digits")?;
    let sequence = config_get(&sequences, "specs")?;
    let Some(width) = parse_number(&digits) else {
        bail!("id.digits inválido em {}: '{digits}'", config.display());
    };
    let Some(number) = parse_number(&sequence) else {
        bail!("specs inválido em {}: '{sequence}'", sequences.display());
    };
    let spec_id = format!("{prefix}-{number:0width$}", width = width as usize);

    let draft_dir = specs.draft_dir()?;
    let template = specs.templates_dir()?.join(specs.setting("template")?);
    if !template.is_file() {
        bail!("template não encontrado: {}", template.display());
    }
    let file_name = render(
        &specs.setting("file_name")?,
        &HashMap::from([("SPEC_ID", spec_id.clone()), ("SPEC_SLUG", slug)]),
    );
    let target = draft_dir.join(file_name);
    if target.exists() {
        bail!("o arquivo já existe: {}", target.display());
    }

    let now = utc_now();
    let front_matter = render(
        &specs.setting_block("front_matter")?,
        &HashMap::from([
            ("SPEC_ID", spec_id.clone()),
            ("SPEC_TITLE", yaml_escape(&title)),
            ("SPEC_STATUS", specs.status("draft")?),
            ("AUTHOR", yaml_escape(&author(&specs.harness.root))),
            ("DATE", now[..10].to_string()),
            ("DATETIME", now.clone()),
        ]),
    );
    fs::create_dir_all(&draft_dir)?;
    let content = render_lines(
        &fs::read_to_string(&template)?,
        &HashMap::from([
            ("FRONT_MATTER", wrap_front_matter(&front_matter)),
            ("SPEC_ID", spec_id.clone()),
            ("SPEC_TITLE", title),
        ]),
    );
    fs::write(&target, content)?;

    config_set(&sequences, "specs", &(number + 1).to_string())?;
    println!("{spec_id} criada em {}", target.display());
    Ok(())
}

fn prompt(question: &str) -> Result<String> {
    eprint!("{question}");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim_end_matches(['\n', '\r']).to_string())
}

fn parse_number(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

/// Autor da spec: `user.name` do git ou, sem ele, a variável `USER`.
fn author(harness_root: &Path) -> String {
    let configured = Command::new("git")
        .arg("-C")
        .arg(harness_root)
        .args(["config", "user.name"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success());
    match configured {
        Some(output) => String::from_utf8_lossy(&output.stdout)
            .trim_end_matches('\n')
            .to_string(),
        None => std::env::var("USER").unwrap_or_default(),
    }
}

// --- list ---

fn list(specs: &Specs, status_filter: Option<&str>) -> Result<()> {
    let specs_dir = specs.dir()?;
    let prefix = format!("{}/", specs_dir.display());
    let mut rows = Vec::new();
    for file in markdown_files(&specs_dir) {
        let path = Path::new(&file);
        let Ok(id) = frontmatter_get(path, "id") else {
            continue;
        };
        let status = frontmatter_get(path, "status").unwrap_or_default();
        if status_filter.is_some_and(|wanted| !wanted.is_empty() && wanted != status) {
            continue;
        }
        let title = frontmatter_get(path, "title").unwrap_or_default();
        let relative = file.strip_prefix(&prefix).unwrap_or(&file);
        rows.push(format!(
            "| {} | {} | {} | {relative} |",
            table_cell(&id),
            table_cell(&title),
            table_cell(&status)
        ));
    }
    rows.extend(cancelled_rows(specs, status_filter)?);
    if rows.is_empty() {
        println!("Nenhuma spec encontrada.");
        return Ok(());
    }
    println!("| ID | Título | Status | Arquivo |");
    println!("|---|---|---|---|");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

/// Linhas das specs canceladas, que ficam no arquivo; as finalizadas continuam fora da lista.
fn cancelled_rows(specs: &Specs, status_filter: Option<&str>) -> Result<Vec<String>> {
    let cancelled = cancelled_status(specs);
    if status_filter.is_some_and(|wanted| !wanted.is_empty() && wanted != cancelled) {
        return Ok(Vec::new());
    }
    let Ok(entries) = fs::read_dir(specs.harness.path("archive")?) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("spec.md"))
        .filter(|file| file.is_file())
        .collect();
    files.sort();
    let rows = files
        .iter()
        .filter(|file| frontmatter_get(file, "status").is_ok_and(|status| status == cancelled))
        .filter_map(|file| {
            let id = frontmatter_get(file, "id").ok()?;
            let title = frontmatter_get(file, "title").unwrap_or_default();
            let relative = file.strip_prefix(&specs.harness.root).unwrap_or(file);
            Some(format!(
                "| {} | {} | {} | {} |",
                table_cell(&id),
                table_cell(&title),
                table_cell(&cancelled),
                relative.display()
            ))
        })
        .collect();
    Ok(rows)
}

fn table_cell(value: &str) -> String {
    value.replace('|', "\\|")
}

/// Arquivos `.md` da pasta e das subpastas, em ordem de bytes do caminho.
fn markdown_files(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "md") {
                files.push(path.display().to_string());
            }
        }
    }
    files.sort();
    files
}

// --- refine, validate e mark-refined ---

fn refine(specs: &Specs, spec_id: Option<String>, kind: Option<String>) -> Result<()> {
    let spec_id = spec_id.unwrap_or_default();
    if spec_id.is_empty() || spec_id.starts_with('-') {
        bail!("{REFINE_USAGE}");
    }
    match kind.filter(|kind| !kind.is_empty()) {
        Some(kind) => create_refined(specs, &spec_id, &kind),
        None => bail!("informe o tipo. {REFINE_USAGE}"),
    }
}

fn create_refined(specs: &Specs, spec_id: &str, kind: &str) -> Result<()> {
    let sections = sections_for_type(specs, kind)?;
    let draft = find_draft(specs, spec_id)?;
    let draft_status = specs.status("draft")?;
    let status = frontmatter_get(&draft, "status")?;
    if status != draft_status {
        bail!("a spec {spec_id} está com status '{status}'; só specs com status '{draft_status}' podem ser refinadas");
    }

    let target = specs
        .refined_dir()?
        .join(draft.file_name().unwrap_or_default());
    if target.exists() {
        bail!(
            "a spec refinada já existe: {}. Preencha-a e rode: vostok spec validate {spec_id}",
            target.display()
        );
    }

    let template = specs
        .templates_dir()?
        .join(specs.setting("refined_template")?);
    if !template.is_file() {
        bail!("template não encontrado: {}", template.display());
    }
    let history = existing_section_template(specs, &specs.setting("adjustment_history_section")?)?;
    let mut content = String::new();
    for section in &sections {
        let section_template = existing_section_template(specs, section)?;
        content.push_str(read_trimmed(&section_template)?.as_str());
        content.push_str("\n\n");
    }

    let now = utc_now();
    let specs_dir = format!("{}/", specs.dir()?.display());
    let draft_path = draft.display().to_string();
    let source = draft_path.strip_prefix(&specs_dir).unwrap_or(&draft_path);
    let overrides = render(
        &specs.setting_block("refined_front_matter")?,
        &HashMap::from([
            ("SPEC_TYPE", kind.to_string()),
            ("SPEC_STATUS", specs.status("refined")?),
            ("SOURCE_PATH", yaml_escape(source)),
            ("DATE", now[..10].to_string()),
            ("DATETIME", now.clone()),
        ]),
    );
    let draft_content = fs::read_to_string(&draft)?;
    let base = frontmatter_lines(&draft_content).unwrap_or_default();
    let front_matter = merge_front_matter(&base, overrides.trim_end_matches('\n'));

    fs::create_dir_all(specs.refined_dir()?)?;
    let refined = render_lines(
        &fs::read_to_string(&template)?,
        &HashMap::from([
            ("FRONT_MATTER", wrap_front_matter(&front_matter)),
            ("SPEC_ID", spec_id.to_string()),
            ("SPEC_TITLE", frontmatter_get(&draft, "title")?),
            (
                "SECTIONS",
                content.strip_suffix("\n\n").unwrap_or(&content).to_string(),
            ),
            ("ADJUSTMENT_HISTORY", read_trimmed(&history)?),
        ]),
    );
    fs::write(&target, refined)?;
    println!(
        "Spec refinada {spec_id} ({kind}) criada em {}",
        target.display()
    );
    Ok(())
}

fn sections_for_type(specs: &Specs, kind: &str) -> Result<Vec<String>> {
    let types = config_list(&specs.config(), "types")?;
    if !types.iter().any(|known| known == kind) {
        let listed: String = types.iter().map(|known| format!("{known} ")).collect();
        bail!("tipo inválido '{kind}'. Tipos: {listed}");
    }
    config_list(&specs.config(), &format!("sections_{kind}"))
}

fn existing_section_template(specs: &Specs, section: &str) -> Result<PathBuf> {
    let template = specs.section_template(section)?;
    if !template.is_file() {
        bail!("template de seção não encontrado: {}", template.display());
    }
    Ok(template)
}

/// Conteúdo do arquivo sem as quebras de linha finais, como no `$(cat arquivo)` dos scripts.
fn read_trimmed(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?.trim_end_matches('\n').to_string())
}

fn wrap_front_matter(front_matter: &str) -> String {
    format!("---\n{}\n---", front_matter.trim_end_matches('\n'))
}

/// Preenche o template e termina cada linha com quebra, como o `render` em awk dos scripts.
fn render_lines(template: &str, values: &HashMap<&str, String>) -> String {
    let mut out = render(template, values);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Junta dois front-matters: cada chave de `overrides` substitui a de mesmo nome em `base`, na
/// mesma posição e com todas as linhas do valor antigo; as chaves novas entram no fim.
fn merge_front_matter(base: &[&str], overrides: &str) -> String {
    let mut order = Vec::new();
    let mut line_of: HashMap<&str, &str> = HashMap::new();
    for line in overrides.split('\n') {
        if let Some(key) = front_matter_key(line) {
            order.push(key);
            line_of.insert(key, line);
        }
    }
    let mut out = Vec::new();
    let mut used = Vec::new();
    let mut skipping = false;
    for line in base {
        if let Some(key) = front_matter_key(line) {
            skipping = line_of.contains_key(key);
            if skipping {
                out.push(line_of[key]);
                used.push(key);
            }
        }
        if !skipping && !line.is_empty() {
            out.push(line);
        }
    }
    for key in order {
        if !used.contains(&key) {
            out.push(line_of[key]);
        }
    }
    out.join("\n")
}

fn front_matter_key(line: &str) -> Option<&str> {
    let end = line.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))?;
    (end > 0 && line[end..].starts_with(':')).then(|| &line[..end])
}

fn validate_refined(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_refined_to_mark(specs, spec_id)?;
    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        bail!(
            "a spec refinada {spec_id} tem problemas:\n{}",
            errors.join("\n")
        );
    }
    println!("Spec refinada {spec_id} válida: {}", refined.display());
    Ok(())
}

fn mark_refined(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_refined_to_mark(specs, spec_id)?;
    let draft = find_draft(specs, spec_id)?;
    let draft_status = specs.status("draft")?;
    let refined_status = specs.status("refined")?;
    let status = frontmatter_get(&draft, "status")?;
    if status != draft_status {
        bail!("o rascunho de {spec_id} já está com status '{status}'. Para mudar a refinada, use a skill adjust-spec");
    }
    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        bail!(
            "a spec refinada {spec_id} tem problemas:\n{}",
            errors.join("\n")
        );
    }

    let hash_field = specs.setting("content_hash_field")?;
    frontmatter_put(&refined, &hash_field, &content_hash(&refined)?)?;
    frontmatter_set(&draft, "status", &refined_status)?;
    println!(
        "Spec {spec_id} marcada como refinada: {}",
        refined.display()
    );
    println!(
        "Status do rascunho alterado para '{refined_status}': {}",
        draft.display()
    );
    Ok(())
}

fn find_draft(specs: &Specs, spec_id: &str) -> Result<PathBuf> {
    let draft_dir = specs.draft_dir()?;
    match find_by_id(&draft_dir, spec_id) {
        Some(draft) => Ok(draft),
        None => bail!("spec {spec_id} não encontrada em {}", draft_dir.display()),
    }
}

fn find_refined_to_mark(specs: &Specs, spec_id: &str) -> Result<PathBuf> {
    let refined_dir = specs.refined_dir()?;
    match find_by_id(&refined_dir, spec_id) {
        Some(refined) => Ok(refined),
        None => bail!(
            "spec refinada {spec_id} não encontrada em {}. Crie-a com: vostok spec refine {spec_id} <tipo>",
            refined_dir.display()
        ),
    }
}

/// Primeiro `.md` da pasta, em ordem de nome, cujo front-matter tem o `id` informado.
fn find_by_id(dir: &Path, spec_id: &str) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path.extension().is_some_and(|ext| ext == "md")
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .find(|file| frontmatter_get(file, "id").is_ok_and(|id| id == spec_id))
}

// --- Validação da refinada ---

/// Um problema por item. Vazio quando a refinada está válida.
/// Confere o campo `parent` pelo mapa de níveis e pela existência do projeto.
fn parent_errors(harness: &Harness, content: &str) -> Vec<String> {
    let Some(parent) = project::spec_parent(content) else {
        return Vec::new();
    };
    let map = project::hierarchy(harness);
    let Some(expected) = map.parent_level("spec") else {
        return Vec::new();
    };
    let Some(level) = map.level_of_id(&parent) else {
        return vec![format!(
            "o campo 'parent' aponta para {parent}, de nível desconhecido; o pai de uma spec precisa ser do nível '{}'",
            expected.kind
        )];
    };
    if level.kind != expected.kind {
        return vec![format!(
            "o campo 'parent' aponta para {parent}, do nível '{}'; o pai de uma spec precisa ser do nível '{}'",
            level.kind, expected.kind
        )];
    }
    let live = project::project_dir(harness, &parent).join(project::STATE_FILE);
    let archived = harness
        .path("archive")
        .map(|dir| dir.join(&parent).join(project::STATE_FILE));
    if live.is_file() || archived.map(|file| file.is_file()).unwrap_or(false) {
        return Vec::new();
    }
    vec![format!(
        "o campo 'parent' aponta para {parent}, que não existe"
    )]
}

fn refined_errors(specs: &Specs, file: &Path) -> Result<Vec<String>> {
    let content = fs::read_to_string(file)?;
    let mut errors: Vec<String> = template_leftovers(&content)
        .into_iter()
        .map(|(line, text)| format!("variável sem preencher: {line}:{text}"))
        .collect();
    errors.extend(parent_errors(&specs.harness, &content));

    let kind = frontmatter_get(file, "type").unwrap_or_default();
    if !config_list(&specs.config(), "types")?.contains(&kind) {
        errors.push(format!(
            "o campo 'type' do front-matter é inválido: '{kind}'"
        ));
        return Ok(errors);
    }
    let sections = config_list(&specs.config(), &format!("sections_{kind}"))?;
    let has = |name: &str| sections.iter().any(|section| section == name);
    let rows_of = |section: &str| -> Result<Vec<String>> {
        let heading = specs.section_heading(section)?;
        Ok(markdown_section(&content, &heading)
            .map(|text| markdown_table_rows(&text))
            .unwrap_or_default())
    };

    for section in &sections {
        let heading = specs.section_heading(section)?;
        let template = fs::read_to_string(specs.section_template(section)?).unwrap_or_default();
        match markdown_section(&content, &heading) {
            None => errors.push(format!("seção ausente: '## {heading}'")),
            Some(text) if template.lines().any(|line| line.starts_with('|')) => {
                if markdown_table_rows(&text).is_empty() {
                    errors.push(format!("a tabela da seção '{heading}' está vazia (use uma linha com '-' se não se aplica)"));
                }
            }
            Some(text) if text.trim().is_empty() => {
                errors.push(format!("a seção '{heading}' está vazia"));
            }
            Some(_) => {}
        }
    }

    if has("functional-requirements") {
        let mut rows = rows_of("functional-requirements")?;
        if rows.is_empty() {
            rows.push(String::new());
        }
        for row in rows {
            let requirement = markdown_cell(&row, 1);
            if requirement == "-" {
                continue;
            }
            if !is_requirement_id(&requirement) {
                errors.push(format!(
                    "ID de requisito funcional inválido: '{requirement}' (use RF-01, RF-02...)"
                ));
                continue;
            }
            for section in ["test-cases", "acceptance-criteria"] {
                if !has(section) {
                    continue;
                }
                let heading = specs.section_heading(section)?;
                let text = markdown_section(&content, &heading).unwrap_or_default();
                if !mentions(&text, &requirement) {
                    errors.push(format!("{requirement} não aparece em '{heading}'"));
                }
            }
        }
    }

    if has("synthesis") {
        let synthesis = rows_of("synthesis")?.join("\n");
        for section in ["thesis", "antithesis"] {
            if !has(section) {
                continue;
            }
            for row in rows_of(section)? {
                let argument = markdown_cell(&row, 1);
                if argument != "-" && !mentions(&synthesis, &argument) {
                    errors.push(format!(
                        "{argument} ('{}') não é considerado em nenhuma conclusão da síntese",
                        specs.section_heading(section)?
                    ));
                }
            }
        }
    }

    if has("affected-components") {
        errors.extend(component_errors(
            &content,
            &specs.project_root()?.display().to_string(),
            &rows_of("affected-components")?,
            &disk_check(specs, file)?,
        ));
    }
    Ok(errors)
}

fn component_errors(content: &str, root: &str, rows: &[String], check: &DiskCheck) -> Vec<String> {
    let components: Vec<(String, String)> = rows
        .iter()
        .map(|row| {
            (
                markdown_cell(row, 1).replace('`', ""),
                markdown_cell(row, 2),
            )
        })
        .filter(|(path, _)| path != "-")
        .collect();
    let mut cited = backticked_paths(content);
    cited.extend(
        components
            .iter()
            .map(|(path, _)| trim_trailing_slashes(path).to_string()),
    );

    let mut errors = Vec::new();
    for (path, action) in &components {
        if !format!(" {COMPONENT_ACTIONS} ").contains(&format!(" {action} ")) {
            errors.push(format!(
                "ação inválida para '{path}': '{action}' (use: {COMPONENT_ACTIONS})"
            ));
            continue;
        }
        match check.existed(root, path) {
            Some(true) if action == "criar" => {
                errors.push(format!("'{path}' já existe; use a ação 'alterar'"));
            }
            Some(false) if action != "criar" => errors.push(format!(
                "'{path}' não existe em {root}; use a ação 'criar' ou corrija o caminho"
            )),
            _ => {}
        }
        let folder = trim_trailing_slashes(path);
        if folder.is_empty() {
            continue;
        }
        let inner = inner_paths(folder, &cited);
        if action != "remover" && !inner.is_empty() {
            errors.push(folder_with_cited_paths_error(folder, &inner));
        } else if action == "alterar" && Path::new(&format!("{root}/{folder}")).is_dir() {
            errors.push(format!(
                "'{folder}' é uma pasta; com a ação 'alterar', liste os arquivos ou as subpastas que mudam"
            ));
        }
    }
    errors
}

const APPROVED_DISK_FIELD: &str = "approved_disk";
const DISK_PRESENT: &str = "existe";
const DISK_ABSENT: &str = "ausente";

/// De onde vem a existência de cada componente. O disco atual deixa de servir depois que as
/// tarefas criam e apagam os caminhos da spec (SPEC-068).
enum DiskCheck {
    Current,
    Snapshot(Vec<(String, bool)>),
    Skip,
}

impl DiskCheck {
    /// A existência do caminho para a conferência da ação; `None` quando ela não roda.
    fn existed(&self, root: &str, path: &str) -> Option<bool> {
        let on_disk = || Path::new(&format!("{root}/{path}")).exists();
        match self {
            DiskCheck::Skip => None,
            DiskCheck::Snapshot(entries) => Some(
                entries
                    .iter()
                    .find(|(entry, _)| entry == path)
                    .map_or_else(on_disk, |(_, existed)| *existed),
            ),
            DiskCheck::Current => Some(on_disk()),
        }
    }
}

/// O retrato gravado na aprovação; `None` quando a chave não existe, mesmo com a lista `[]`.
fn approved_disk(file: &Path) -> Option<Vec<(String, bool)>> {
    frontmatter_get(file, APPROVED_DISK_FIELD).ok()?;
    Some(
        id_list_field(file, APPROVED_DISK_FIELD)
            .iter()
            .filter_map(|item| item.rsplit_once('='))
            .map(|(path, value)| (path.to_string(), value == DISK_PRESENT))
            .collect(),
    )
}

fn tasks_folder_exists(specs: &Specs, file: &Path) -> Result<bool> {
    Ok(specs
        .harness
        .path("tasks")?
        .join(frontmatter_get(file, "id")?)
        .is_dir())
}

fn disk_check(specs: &Specs, file: &Path) -> Result<DiskCheck> {
    Ok(match approved_disk(file) {
        Some(entries) => DiskCheck::Snapshot(entries),
        None if tasks_folder_exists(specs, file)? => DiskCheck::Skip,
        None => DiskCheck::Current,
    })
}

/// Caminho e ação de cada linha de "Componentes afetados", sem as linhas `-`.
fn affected_components(specs: &Specs, file: &Path) -> Result<Vec<(String, String)>> {
    let heading = specs.section_heading("affected-components")?;
    let content = fs::read_to_string(file)?;
    Ok(markdown_section(&content, &heading)
        .map(|text| markdown_table_rows(&text))
        .unwrap_or_default()
        .iter()
        .map(|row| {
            (
                markdown_cell(row, 1).replace('`', ""),
                markdown_cell(row, 2),
            )
        })
        .filter(|(path, _)| path != "-")
        .collect())
}

/// Grava ou completa o retrato: entradas gravadas nunca mudam, e só os componentes novos entram.
fn record_approved_disk(specs: &Specs, file: &Path) -> Result<()> {
    let root = specs.project_root()?;
    let stored = approved_disk(file);
    let by_action = stored.is_none() && tasks_folder_exists(specs, file)?;
    let mut entries = stored.unwrap_or_default();
    for (path, action) in affected_components(specs, file)? {
        if entries.iter().any(|(entry, _)| *entry == path) {
            continue;
        }
        let existed = if by_action {
            action != "criar"
        } else {
            root.join(&path).exists()
        };
        entries.push((path, existed));
    }
    let items: Vec<String> = entries
        .iter()
        .map(|(path, existed)| {
            let value = if *existed { DISK_PRESENT } else { DISK_ABSENT };
            format!("{path}={value}")
        })
        .collect();
    frontmatter_put(
        file,
        APPROVED_DISK_FIELD,
        &format!("[{}]", items.join(", ")),
    )
}

/// Caminhos entre crases (fechadas, sem espaço, com `/`) fora de blocos de código.
fn backticked_paths(content: &str) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    let mut in_code = false;
    for line in content.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let parts: Vec<&str> = line.split('`').collect();
        for (index, part) in parts.iter().enumerate() {
            if index % 2 == 0 || index >= parts.len() - 1 {
                continue;
            }
            let path = trim_trailing_slashes(part);
            if is_cited_path(path) {
                paths.insert(path.to_string());
            }
        }
    }
    paths
}

/// Caminho citado: sem espaço, com `/` e sem marcadores de molde como `<modulo>` ou `*.ts` (RN-02).
fn is_cited_path(path: &str) -> bool {
    !path.is_empty()
        && path.contains('/')
        && !path.contains(|c: char| c.is_whitespace() || "<>*{}".contains(c))
}

fn trim_trailing_slashes(path: &str) -> &str {
    path.trim_end_matches('/')
}

/// Até quatro caminhos citados dentro da pasta; o quarto só indica que há mais.
fn inner_paths(folder: &str, cited: &BTreeSet<String>) -> Vec<String> {
    let prefix = format!("{folder}/");
    cited
        .iter()
        .filter(|path| path.starts_with(&prefix))
        .take(4)
        .cloned()
        .collect()
}

fn folder_with_cited_paths_error(folder: &str, inner: &[String]) -> String {
    let more = if inner.len() > 3 { ", ..." } else { "" };
    let list = inner[..inner.len().min(3)].join(", ");
    format!(
        "'{folder}' contém caminhos citados na spec ({list}{more}); liste os caminhos específicos no lugar da pasta"
    )
}

fn parse_ids(value: &str) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for id in value.split(',').map(str::trim).filter(|id| !id.is_empty()) {
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    if ids.is_empty() {
        bail!("informe ao menos um ID em --ids");
    }
    Ok(ids)
}

/// IDs da primeira coluna das tabelas da spec, fora dos blocos de código.
fn spec_item_ids(content: &str) -> BTreeSet<String> {
    let mut in_code = false;
    let mut tables = String::new();
    for line in front_matter_body(content).lines() {
        if is_code_fence(line) {
            in_code = !in_code;
        } else if !in_code && line.starts_with('|') {
            tables.push_str(line);
            tables.push('\n');
        } else if !in_code {
            tables.push('\n');
        }
    }
    markdown_table_rows(&tables)
        .iter()
        .map(|row| markdown_cell(row, 1))
        .filter(|cell| has_id_shape(cell))
        .collect()
}

fn has_id_shape(value: &str) -> bool {
    let Some((letters, digits)) = value.split_once('-') else {
        return false;
    };
    !letters.is_empty()
        && letters.bytes().all(|b| b.is_ascii_uppercase())
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
}

fn id_list_field(file: &Path, key: &str) -> Vec<String> {
    frontmatter_get(file, key)
        .unwrap_or_default()
        .trim_matches(|c: char| c == '[' || c == ']' || c.is_whitespace())
        .split(',')
        .map(|id| id.trim().trim_matches(['"', '\'']).to_string())
        .filter(|id| !id.is_empty() && id != "null")
        .collect()
}

fn is_requirement_id(value: &str) -> bool {
    value
        .strip_prefix("RF-")
        .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// O ID aparece numa linha sem letra maiúscula, dígito ou hífen antes e sem dígito depois.
fn mentions(text: &str, id: &str) -> bool {
    text.lines().any(|line| {
        (0..=line.len())
            .filter(|&start| line.is_char_boundary(start) && line[start..].starts_with(id))
            .any(|start| {
                let before = line[..start].chars().next_back();
                let after = line[start + id.len()..].chars().next();
                before.is_none_or(|c| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
                    && after.is_none_or(|c| !c.is_ascii_digit())
            })
    })
}

/// Pendências abertas: linhas da seção de pendências cuja primeira coluna não é `-`.
fn open_pending(specs: &Specs, file: &Path) -> Result<Vec<String>> {
    let content = fs::read_to_string(file)?;
    let heading = specs.setting("pending_heading")?;
    let rows = markdown_section(&content, &heading)
        .map(|text| markdown_table_rows(&text))
        .unwrap_or_default();
    Ok(rows
        .iter()
        .filter(|row| markdown_cell(row, 1) != "-")
        .map(|row| format!("{}: {}", markdown_cell(row, 2), markdown_cell(row, 3)))
        .collect())
}

/// SHA-256 do conteúdo depois do front-matter, sem `\r` no fim das linhas.
fn content_hash(file: &Path) -> Result<String> {
    Ok(sha256_hex(
        front_matter_body(&fs::read_to_string(file)?).as_bytes(),
    ))
}

fn front_matter_body(content: &str) -> String {
    let mut inside = false;
    let mut body = String::new();
    for (index, raw) in content.split_terminator('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            inside = false;
        } else if !inside {
            body.push_str(line);
            body.push('\n');
        }
    }
    body
}

// --- adjust ---

fn find_adjustable(specs: &Specs, spec_id: &str) -> Result<PathBuf> {
    find_adjustable_with(specs, spec_id, false)
}

fn find_adjustable_with(specs: &Specs, spec_id: &str, accept_planned: bool) -> Result<PathBuf> {
    let refined_dir = specs.refined_dir()?;
    let Some(refined) = find_by_id(&refined_dir, spec_id) else {
        if find_by_id(&specs.draft_dir()?, spec_id).is_some() {
            bail!("a spec {spec_id} ainda não foi refinada; só specs refinadas são ajustadas");
        }
        bail!(
            "spec refinada {spec_id} não encontrada em {}",
            refined_dir.display()
        );
    };
    let status = frontmatter_get(&refined, "status").unwrap_or_default();
    let refined_status = specs.status("refined")?;
    let approved_status = specs.status("approved")?;
    if status == specs.status("planned")? && accept_planned {
        return Ok(refined);
    }
    if status == specs.status("planned")? {
        bail!("a spec {spec_id} está com status '{status}': as tarefas já foram criadas, e mudá-la exige um novo ciclo");
    }
    if status != refined_status && status != approved_status {
        bail!("a spec {spec_id} está com status '{status}'; só specs com status '{refined_status}' ou '{approved_status}' são ajustadas");
    }
    Ok(refined)
}

fn record_manual(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_adjustable(specs, spec_id)?;
    let hash_field = specs.setting("content_hash_field")?;
    let stored = frontmatter_get(&refined, &hash_field).unwrap_or_default();
    if stored == content_hash(&refined)? {
        println!("Nenhuma edição manual.");
        return Ok(());
    }

    let summary = manual_summary(specs, &refined)?;
    let origin = specs.setting("adjustment_origins.manual")?;
    let count = record_adjustment(specs, &refined, &origin, &summary)?;
    println!("Ajuste manual {count} registrado em {spec_id}: {summary}");
    drop_approval(specs, &refined, spec_id)?;

    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        println!("Problemas de validação:\n{}", errors.join("\n"));
    }
    Ok(())
}

fn validate_adjustable(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_adjustable(specs, spec_id)?;
    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        bail!(
            "a spec refinada {spec_id} tem problemas:\n{}",
            errors.join("\n")
        );
    }
    println!("Spec refinada {spec_id} válida: {}", refined.display());
    Ok(())
}

fn record(
    specs: &Specs,
    spec_id: &str,
    summary: &str,
    ids: Option<&str>,
    revisor: bool,
) -> Result<()> {
    let summary = clean_summary(summary)?;
    let ids = ids.map(parse_ids).transpose()?;
    let refined = find_adjustable_with(specs, spec_id, true)?;
    let status = frontmatter_get(&refined, "status").unwrap_or_default();
    let planned = status == specs.status("planned")?;
    if planned && ids.is_none() {
        bail!("a spec {spec_id} está com status '{status}'; informe os IDs mudados pelo ajuste em --ids (vostok spec adjust record {spec_id} \"resumo\" --ids RF-01,CT-02); nenhum ajuste registrado");
    }
    let errors = refined_errors(specs, &refined)?;
    if !errors.is_empty() {
        bail!(
            "a spec refinada {spec_id} tem problemas; nenhum ajuste registrado:\n{}",
            errors.join("\n")
        );
    }
    let mut changed = id_list_field(&refined, "changed_ids");
    if let Some(ids) = &ids {
        let known = spec_item_ids(&fs::read_to_string(&refined)?);
        let unknown: Vec<&str> = ids
            .iter()
            .filter(|id| !known.contains(*id))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            bail!(
                "IDs inexistentes na spec {spec_id}: {}; nenhum ajuste registrado",
                unknown.join(", ")
            );
        }
    }
    let origin = if revisor {
        specs
            .setting("adjustment_origins.reviewer")
            .unwrap_or_else(|_| "revisor".to_string())
    } else {
        specs.setting("adjustment_origins.agent")?
    };
    let count = record_adjustment(specs, &refined, &origin, &summary)?;
    println!(
        "Ajuste {count} registrado em {spec_id}: {}",
        refined.display()
    );
    if let Some(ids) = ids.filter(|_| planned || !changed.is_empty()) {
        for id in ids {
            if !changed.contains(&id) {
                changed.push(id);
            }
        }
        frontmatter_put(
            &refined,
            "changed_ids",
            &format!("[{}]", changed.join(", ")),
        )?;
        println!(
            "IDs mudados gravados em changed_ids: {}; a reaprovação trata as tarefas que os cobrem.",
            changed.join(", ")
        );
    }
    drop_approval(specs, &refined, spec_id)
}

/// Resumo de um ajuste do agente: sem espaços nas pontas de cada linha e numa linha só.
fn clean_summary(summary: &str) -> Result<String> {
    let cleaned = summary
        .split('\n')
        .map(|line| line.trim_matches(|c: char| c.is_ascii_whitespace()))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end_matches('\n')
        .to_string();
    if cleaned.is_empty() {
        bail!("o resumo do ajuste está vazio");
    }
    if cleaned.contains('\n') {
        bail!("o resumo não pode ter quebra de linha; separe os itens com '; '");
    }
    Ok(cleaned)
}

/// Derruba a aprovação de uma spec aprovada e avisa. Não faz nada numa spec só refinada.
fn drop_approval(specs: &Specs, file: &Path, spec_id: &str) -> Result<()> {
    let status = frontmatter_get(file, "status").unwrap_or_default();
    if status != specs.status("approved")? && status != specs.status("planned")? {
        return Ok(());
    }
    let refined_status = specs.status("refined")?;
    frontmatter_set(file, "status", &refined_status)?;
    frontmatter_put(file, &specs.setting("approved_at_field")?, "null")?;
    frontmatter_put(file, &specs.setting("approved_hash_field")?, "null")?;
    record_status(file, &refined_status)?;
    println!("Aprovação de {spec_id} derrubada: o status voltou para '{refined_status}'.");
    Ok(())
}

fn manual_summary(specs: &Specs, file: &Path) -> Result<String> {
    let summary = specs.setting("manual_adjustment_summary")?;
    let sections = changed_sections(
        &fs::read_to_string(file)?,
        &changed_lines(file),
        &specs.history_heading()?,
    );
    Ok(if sections.is_empty() {
        summary
    } else {
        format!("{summary}: {}", sections.join(", "))
    })
}

/// Linha inicial de cada trecho alterado desde o último commit. Vazio fora do git.
fn changed_lines(file: &Path) -> Vec<usize> {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else {
        return Vec::new();
    };
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.arg("-C").arg(dir).args(args).arg(name);
        command.stdin(Stdio::null()).stderr(Stdio::null());
        command
    };
    let tracked = git(&["ls-files", "--error-unmatch", "--"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !tracked {
        return Vec::new();
    }
    let Ok(diff) = git(&["diff", "-U0", "HEAD", "--"]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&diff.stdout)
        .lines()
        .filter_map(hunk_start)
        .collect()
}

/// Linha inicial do lado novo de um cabeçalho `@@ -a,b +N,M @@`.
fn hunk_start(line: &str) -> Option<usize> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(' ')?;
    if old.is_empty() || !old.bytes().all(|b| b.is_ascii_digit() || b == b',') {
        return None;
    }
    let rest = rest.strip_prefix('+')?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Seções (`## `) das linhas alteradas, sem o front-matter e sem a seção de histórico.
fn changed_sections(content: &str, changed: &[usize], skip: &str) -> Vec<String> {
    let mut in_front_matter = false;
    let mut in_code = false;
    let mut heading = "";
    let mut sections: Vec<String> = Vec::new();
    for (index, raw) in content.split_terminator('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if index == 0 && line == "---" {
            in_front_matter = true;
            continue;
        }
        if in_front_matter {
            in_front_matter = line != "---";
            continue;
        }
        if is_code_fence(line) {
            in_code = !in_code;
        }
        if !in_code {
            heading = line.strip_prefix("## ").unwrap_or(heading);
        }
        let counts = changed.contains(&(index + 1))
            && !heading.is_empty()
            && heading != skip
            && !sections.iter().any(|seen| seen == heading);
        if counts {
            sections.push(heading.to_string());
        }
    }
    sections
}

fn is_code_fence(line: &str) -> bool {
    line.trim_start_matches([' ', '\t']).starts_with("```")
}

/// Registra um ajuste: linha no histórico, contagem, datas e, por último, o hash do conteúdo.
/// Sem a seção de histórico, avisa e termina com erro sem alterar o arquivo.
fn record_adjustment(specs: &Specs, file: &Path, origin: &str, summary: &str) -> Result<u64> {
    let count = frontmatter_get(file, "adjustments")
        .ok()
        .and_then(|value| parse_number(&value))
        .unwrap_or(0)
        + 1;
    let now = utc_now();
    let heading = specs.history_heading()?;
    let row = format!(
        "| {count} | {} | {origin} | {} |",
        &now[..10],
        summary.replace('|', "\\|")
    );
    let Some(updated) = append_history_row(&fs::read_to_string(file)?, &heading, &row) else {
        eprintln!("seção ausente: '## {heading}'; nenhum ajuste registrado");
        std::process::exit(1);
    };
    fs::write(file, updated)?;
    frontmatter_put(file, "adjustments", &count.to_string())?;
    frontmatter_put(file, "adjusted_at", &now)?;
    frontmatter_put(file, "updated_at", &now)?;
    let hash_field = specs.setting("content_hash_field")?;
    frontmatter_put(file, &hash_field, &content_hash(file)?)?;
    Ok(count)
}

/// Acrescenta a linha depois da última linha de tabela da seção de histórico.
fn append_history_row(content: &str, heading: &str, row: &str) -> Option<String> {
    let heading = format!("## {heading}");
    let lines: Vec<&str> = content.split_terminator('\n').collect();
    let mut in_code = false;
    let mut inside = false;
    let mut at = None;
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if is_code_fence(line) {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if line == heading {
            inside = true;
            at = Some(index);
            continue;
        }
        if inside && line.starts_with("## ") {
            inside = false;
        }
        if inside && line.starts_with('|') {
            at = Some(index);
        }
    }
    let at = at?;
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        out.push_str(line);
        out.push('\n');
        if index == at {
            out.push_str(row);
            out.push('\n');
        }
    }
    Some(out)
}

/// Campo do front-matter com cada mudança de status da spec: `<data> <status>`, separadas por `; `.
pub const STATUS_HISTORY_FIELD: &str = "status_history";

/// Acrescenta a mudança de status ao histórico do front-matter, fora do corpo e dos hashes (RF-12).
pub fn record_status(file: &Path, status: &str) -> Result<()> {
    let history = frontmatter_get(file, STATUS_HISTORY_FIELD).unwrap_or_default();
    let entry = format!("{} {status}", utc_now());
    let history = if history.is_empty() {
        entry
    } else {
        format!("{history}; {entry}")
    };
    frontmatter_put(file, STATUS_HISTORY_FIELD, &history)
}

/// Como `frontmatter_set`, mas acrescenta a chave no fim do front-matter se ela não existir.
pub(crate) fn frontmatter_put(path: &Path, key: &str, value: &str) -> Result<()> {
    if frontmatter_set(path, key, value).is_ok() {
        return Ok(());
    }
    let content = fs::read_to_string(path)?;
    let mut inside = false;
    let mut found = false;
    let mut out = String::new();
    for (index, raw) in content.split_terminator('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            out.push_str(&format!("{key}: {value}\n"));
            inside = false;
            found = true;
        }
        out.push_str(raw);
        out.push('\n');
    }
    if !found {
        bail!("Front-matter não encontrado em {}", path.display());
    }
    fs::write(path, out)?;
    Ok(())
}

// --- cancel ---

fn cancelled_status(specs: &Specs) -> String {
    specs
        .status("cancelled")
        .unwrap_or_else(|_| "cancelled".to_string())
}

fn cancellable_statuses(specs: &Specs) -> Result<Vec<String>> {
    ["draft", "refined", "approved", "planned"]
        .iter()
        .map(|name| specs.status(name))
        .collect()
}

/// Caminho relativo à raiz do projeto, para as mensagens; fora dela, o caminho inteiro.
fn project_relative(specs: &Specs, path: &Path) -> String {
    let path = normalize_lexically(path);
    specs
        .project_root()
        .ok()
        .and_then(|root| path.strip_prefix(root).ok().map(Path::to_path_buf))
        .unwrap_or(path)
        .display()
        .to_string()
        .trim_start_matches('/')
        .to_string()
}

fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let destination = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &destination)?;
        } else {
            fs::copy(entry.path(), destination)?;
        }
    }
    Ok(())
}

/// O que acompanha a spec cancelada para o arquivo; cada item só quando existe.
struct CancelSources {
    spec: PathBuf,
    draft: Option<PathBuf>,
    tasks: Option<PathBuf>,
    plan: Option<PathBuf>,
    decisions: Option<PathBuf>,
}

impl CancelSources {
    fn collect(specs: &Specs, spec_id: &str, spec: PathBuf) -> Result<Self> {
        let tasks = specs.harness.path("tasks")?.join(spec_id);
        let plan = specs.harness.path("plans")?.join(format!("{spec_id}.md"));
        let decisions = decisions_file(&specs.harness, spec_id)?;
        let draft = find_by_id(&specs.draft_dir()?, spec_id).filter(|draft| *draft != spec);
        Ok(Self {
            spec,
            draft,
            tasks: tasks.is_dir().then_some(tasks),
            plan: plan.is_file().then_some(plan),
            decisions: decisions.is_file().then_some(decisions),
        })
    }

    fn remove_originals(&self) -> Result<()> {
        fs::remove_file(&self.spec)?;
        if let Some(draft) = &self.draft {
            fs::remove_file(draft)?;
        }
        if let Some(tasks) = &self.tasks {
            fs::remove_dir_all(tasks)?;
        }
        for file in [&self.plan, &self.decisions].into_iter().flatten() {
            fs::remove_file(file)?;
        }
        Ok(())
    }
}

fn cancel(specs: &Specs, spec_id: &str, motivo: Option<&str>) -> Result<()> {
    let motivo = motivo.map(str::trim).unwrap_or_default();
    if motivo.is_empty() {
        bail!("o cancelamento precisa do motivo em --motivo; nada foi alterado");
    }
    let Some(spec) = find_spec_any(specs, spec_id)? else {
        match archived_spec(specs, spec_id)? {
            Some(archived) => {
                let status = frontmatter_get(&archived, "status").unwrap_or_default();
                bail!("a {spec_id} já terminou ({status}); nada foi alterado")
            }
            None => bail!("spec {spec_id} não encontrada"),
        }
    };
    let status = frontmatter_get(&spec, "status").unwrap_or_default();
    let cancelled = cancelled_status(specs);
    if status == specs.status("implemented")? {
        bail!("a {spec_id} está {status}; uma spec implementada segue pelo vostok finalize");
    }
    if status == specs.status("archived")? || status == cancelled {
        bail!("a {spec_id} já terminou ({status}); nada foi alterado");
    }
    if !cancellable_statuses(specs)?.contains(&status) {
        bail!("a {spec_id} está {status}; só specs de draft a planned são canceladas");
    }
    refuse_running_tasks(specs, spec_id)?;
    let target = specs.harness.path("archive")?.join(spec_id);
    if target.exists() {
        bail!(
            "o destino do arquivo já existe: {}; nada foi alterado",
            project_relative(specs, &target)
        );
    }
    let sources = CancelSources::collect(specs, spec_id, spec)?;
    let revoked = match copy_cancelled(&sources, &target, &cancelled, motivo) {
        Ok(revoked) => revoked,
        Err(error) => {
            let _ = fs::remove_dir_all(&target);
            bail!("{error}\nfalha ao copiar para o arquivo; nada foi removido");
        }
    };
    sources.remove_originals()?;
    println!(
        "Spec {spec_id} cancelada e arquivada em {}, com status '{cancelled}'.",
        project_relative(specs, &target)
    );
    println!("Motivo: {motivo}");
    if revoked {
        println!("Aval da {spec_id} revogado.");
    }
    Ok(())
}

/// Cancela a spec com o motivo pela mesma regra do vostok spec cancel; usado pela rota do painel (SPEC-100).
pub fn cancel_spec(harness: &Harness, spec_id: &str, motivo: &str) -> Result<()> {
    let specs = Specs {
        harness: harness.clone(),
    };
    cancel(&specs, spec_id, Some(motivo))
}

/// Recusa o cancelamento quando uma tarefa em execução ou executada deixou arquivos sem commit.
fn refuse_running_tasks(specs: &Specs, spec_id: &str) -> Result<()> {
    let running = [
        task_status(&specs.harness, "in_progress")?,
        task_status(&specs.harness, "executed")?,
    ];
    let tasks: Vec<String> = spec_tasks(&specs.harness, spec_id)?
        .into_iter()
        .filter(|task| running.contains(&task.status))
        .map(|task| format!("{} ({})", task.id, task.status))
        .collect();
    if tasks.is_empty() {
        return Ok(());
    }
    let plan = rollback_plan(specs, spec_id)?;
    if plan.items.is_empty() && plan.skipped.is_empty() {
        return Ok(());
    }
    bail!(
        "a {spec_id} tem tarefa em execução com arquivos sem commit: {}. Veja o rollback com vostok spec cancel {spec_id} --rollback, ou faça o commit, e cancele de novo; nada foi alterado",
        tasks.join(", ")
    )
}

/// O que o rollback faz com um arquivo; `Restore` leva o commit de origem.
enum RollbackAction {
    Restore(String),
    Remove,
}

struct RollbackItem {
    path: String,
    task: String,
    action: RollbackAction,
}

/// Arquivos do rollback e os que ficam fora dele, com o motivo.
struct Rollback {
    items: Vec<RollbackItem>,
    skipped: Vec<(String, String)>,
}

fn git_ok(root: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Commit de início da tarefa, só quando existe no repositório.
fn task_baseline(
    specs: &Specs,
    root: &Path,
    spec_id: &str,
    task_id: &str,
) -> Result<Option<String>> {
    let dir = specs.harness.path("tasks")?.join(spec_id).join(task_id);
    Ok(TaskDoc::at(&dir)
        .get("baseline_commit")
        .ok()
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty() && sha != "null" && sha != "-")
        .filter(|sha| git_ok(root, &["cat-file", "-e", &format!("{sha}^{{commit}}")])))
}

fn rollback_plan(specs: &Specs, spec_id: &str) -> Result<Rollback> {
    let root = specs.project_root()?;
    if !git_ok(&root, &["rev-parse", "--is-inside-work-tree"]) {
        bail!("o rollback precisa de um repositório git; nada foi alterado");
    }
    let dirty: BTreeSet<String> = changes::dirty_files(&root)?
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let mut plan = Rollback {
        items: Vec::new(),
        skipped: Vec::new(),
    };
    for task in spec_tasks(&specs.harness, spec_id)? {
        let mut baseline = None;
        for path in review::change_paths_of(&specs.harness, spec_id, &task.id)? {
            let seen = plan.items.iter().any(|item| item.path == path)
                || plan.skipped.iter().any(|(skipped, _)| *skipped == path);
            if !dirty.contains(&path) || seen {
                continue;
            }
            let baseline = match &baseline {
                Some(baseline) => baseline,
                None => baseline.insert(task_baseline(specs, &root, spec_id, &task.id)?),
            };
            let tracked = git_ok(&root, &["cat-file", "-e", &format!("HEAD:{path}")]);
            let action = match (tracked, baseline) {
                (false, _) => RollbackAction::Remove,
                (true, Some(sha)) => {
                    // Um commit depois do baseline mexeu no arquivo: só a mudança sem commit sai.
                    if git_ok(&root, &["diff", "--quiet", sha, "HEAD", "--", &path]) {
                        RollbackAction::Restore(sha.clone())
                    } else {
                        RollbackAction::Restore("HEAD".to_string())
                    }
                }
                (true, None) => {
                    plan.skipped
                        .push((path, format!("a {} não tem baseline_commit", task.id)));
                    continue;
                }
            };
            plan.items.push(RollbackItem {
                path,
                task: task.id.clone(),
                action,
            });
        }
    }
    Ok(plan)
}

fn print_rollback(plan: &Rollback) {
    for item in &plan.items {
        match &item.action {
            RollbackAction::Restore(commit) => {
                let short: String = commit.chars().take(7).collect();
                println!("- `{}` (restaurar de {short}): {}", item.path, item.task);
            }
            RollbackAction::Remove => println!("- `{}` (remover): {}", item.path, item.task),
        }
    }
    print_skipped(plan);
}

fn print_skipped(plan: &Rollback) {
    if plan.skipped.is_empty() {
        return;
    }
    println!("Fora do rollback:");
    for (path, reason) in &plan.skipped {
        println!("- `{path}`: {reason}");
    }
}

fn cancel_rollback(specs: &Specs, spec_id: &str, apply: bool) -> Result<()> {
    if find_spec_any(specs, spec_id)?.is_none() {
        bail!("spec {spec_id} não encontrada");
    }
    let plan = rollback_plan(specs, spec_id)?;
    let count = plan.items.len();
    if count == 0 {
        println!("Nenhum arquivo da {spec_id} com mudança sem commit.");
        print_skipped(&plan);
        return Ok(());
    }
    if !apply {
        println!("Rollback da {spec_id}: {count} arquivo(s) com mudança sem commit.");
        print_rollback(&plan);
        println!("Para aplicar: vostok spec cancel {spec_id} --rollback --confirmar");
        return Ok(());
    }
    let root = specs.project_root()?;
    for item in &plan.items {
        match &item.action {
            RollbackAction::Restore(commit) => {
                let source = format!("--source={commit}");
                let args = ["restore", source.as_str(), "--worktree", "--", &item.path];
                if !git_ok(&root, &args) {
                    bail!("falha ao restaurar {} de {commit}", item.path);
                }
            }
            RollbackAction::Remove => fs::remove_file(root.join(&item.path))?,
        }
    }
    println!("Rollback aplicado na {spec_id}: {count} arquivo(s).");
    print_rollback(&plan);
    Ok(())
}

/// Copia a spec e o que a acompanha para o arquivo e marca a cópia como cancelada; devolve se o
/// aval foi revogado. Os originais só são removidos depois, para nada se perder numa falha.
fn copy_cancelled(
    sources: &CancelSources,
    target: &Path,
    cancelled: &str,
    motivo: &str,
) -> Result<bool> {
    fs::create_dir_all(target)?;
    let spec = target.join("spec.md");
    fs::copy(&sources.spec, &spec)?;
    if let Some(tasks) = &sources.tasks {
        copy_tree(tasks, &target.join("tasks"))?;
    }
    if let Some(plan) = &sources.plan {
        fs::copy(plan, target.join("plan.md"))?;
    }
    if let Some(decisions) = &sources.decisions {
        fs::copy(decisions, target.join("decisoes.md"))?;
    }
    let now = utc_now();
    frontmatter_put(&spec, "status", cancelled)?;
    frontmatter_put(&spec, "updated_at", &now)?;
    frontmatter_put(&spec, "cancelled_at", &now)?;
    frontmatter_put(
        &spec,
        "cancel_reason",
        &format!("\"{}\"", yaml_escape(motivo)),
    )?;
    record_status(&spec, cancelled)?;
    match read_autonomy(&spec).filter(|aval| aval.revogado.is_none()) {
        Some(autonomy) => {
            revoke_block(&spec, autonomy, motivo)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

// --- autonomy ---

const AUTONOMY_KEY: &str = "autonomy";
const AUTONOMY_HISTORY_KEY: &str = "autonomy_history";
const AUTONOMY_CONFIG: &str = "autonomy.yml";
const DEFAULT_RULE: &str = "padrao";
const DEFAULT_EVIDENCE_REVIEW: &str = "usuario";

/// Aval de condução autônoma gravado no front-matter da spec (bloco `autonomy`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Autonomy {
    pub(crate) desde: String,
    pub(crate) ate: String,
    pub(crate) motivo: String,
    pub(crate) data: String,
    pub(crate) regra: String,
    pub(crate) projeto: Option<String>,
    pub(crate) revogado: Option<String>,
    pub(crate) revogado_motivo: Option<String>,
}

/// Estado do aval de uma spec; só `Active` autoriza a condução autônoma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutonomyState {
    Active,
    Missing,
    Revoked,
    Ended,
    RuleChanged,
    LimitReached,
}

impl Autonomy {
    fn block_lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!("{AUTONOMY_KEY}:"),
            format!("  desde: {}", self.desde),
            format!("  ate: {}", self.ate),
            format!("  motivo: \"{}\"", yaml_escape(&self.motivo)),
            format!("  data: {}", self.data),
            format!("  regra: {}", self.regra),
        ];
        if let Some(projeto) = &self.projeto {
            lines.push(format!("  projeto: {projeto}"));
        }
        lines.push(format!(
            "  revogado: {}",
            self.revogado.as_deref().unwrap_or("null")
        ));
        if let Some(motivo) = &self.revogado_motivo {
            lines.push(format!("  revogado_motivo: \"{}\"", yaml_escape(motivo)));
        }
        lines
    }

    fn history_item(&self) -> String {
        let revogado_motivo = match &self.revogado_motivo {
            Some(motivo) => format!("\"{}\"", yaml_escape(motivo)),
            None => "null".to_string(),
        };
        let projeto = match &self.projeto {
            Some(projeto) => format!(", projeto: {projeto}"),
            None => String::new(),
        };
        format!(
            "  - {{desde: {}, ate: {}, motivo: \"{}\", data: {}, regra: {}, revogado: {}, revogado_motivo: {revogado_motivo}{projeto}}}",
            self.desde,
            self.ate,
            yaml_escape(&self.motivo),
            self.data,
            self.regra,
            self.revogado.as_deref().unwrap_or("null"),
        )
    }
}

/// Lê o bloco `autonomy` do front-matter; `None` sem o bloco.
fn read_autonomy(file: &Path) -> Option<Autonomy> {
    let content = fs::read_to_string(file).ok()?;
    let lines = frontmatter_lines(&content)?;
    let start = lines
        .iter()
        .position(|line| *line == format!("{AUTONOMY_KEY}:"))?;
    let mut fields: HashMap<&str, String> = HashMap::new();
    for line in lines[start + 1..]
        .iter()
        .take_while(|line| line.starts_with(' '))
    {
        if let Some((key, value)) = line.trim_start().split_once(':') {
            fields.insert(key.trim(), unquoted(value.trim()));
        }
    }
    let field = |key: &str| fields.get(key).cloned().unwrap_or_default();
    let optional = |key: &str| {
        fields
            .get(key)
            .filter(|value| !value.is_empty() && value.as_str() != "null")
            .cloned()
    };
    Some(Autonomy {
        desde: field("desde"),
        ate: field("ate"),
        motivo: field("motivo"),
        data: field("data"),
        regra: field("regra"),
        projeto: optional("projeto"),
        revogado: optional("revogado"),
        revogado_motivo: optional("revogado_motivo"),
    })
}

fn unquoted(value: &str) -> String {
    match value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(inner) => yaml_unescape(inner),
        None => value.to_string(),
    }
}

/// Troca o bloco `autonomy` (a linha da chave e as recuadas abaixo) pelas linhas novas; sem o
/// bloco, acrescenta-as no fim do front-matter. O resto do arquivo fica igual byte a byte.
fn write_autonomy_block(file: &Path, block: &[String]) -> Result<()> {
    rewrite_front_matter(file, |lines| {
        let header = format!("{AUTONOMY_KEY}:");
        match lines.iter().position(|line| *line == header) {
            Some(start) => {
                let end = indented_end(lines, start);
                lines.splice(start..end, block.iter().cloned());
            }
            None => lines.extend(block.iter().cloned()),
        }
    })
}

/// Acrescenta o aval anterior à lista `autonomy_history`, criada antes do bloco `autonomy`.
fn append_autonomy_history(file: &Path, previous: &Autonomy) -> Result<()> {
    rewrite_front_matter(file, |lines| {
        let header = format!("{AUTONOMY_HISTORY_KEY}:");
        match lines.iter().position(|line| *line == header) {
            Some(start) => {
                let end = indented_end(lines, start);
                lines.insert(end, previous.history_item());
            }
            None => {
                let at = lines
                    .iter()
                    .position(|line| *line == format!("{AUTONOMY_KEY}:"))
                    .unwrap_or(lines.len());
                lines.splice(at..at, [header, previous.history_item()]);
            }
        }
    })
}

/// Índice logo depois das linhas recuadas que seguem a chave em `start`.
fn indented_end(lines: &[String], start: usize) -> usize {
    start
        + 1
        + lines[start + 1..]
            .iter()
            .take_while(|line| line.starts_with(' '))
            .count()
}

/// Reescreve só as linhas do front-matter, mantendo os delimitadores e o corpo como estão.
fn rewrite_front_matter(file: &Path, edit: impl FnOnce(&mut Vec<String>)) -> Result<()> {
    let content = fs::read_to_string(file)?;
    let raw: Vec<&str> = content.split_inclusive('\n').collect();
    let is_delimiter = |line: &str| line.trim_end_matches(['\n', '\r']) == "---";
    let closing = match raw.first() {
        Some(first) if is_delimiter(first) => {
            raw.iter().skip(1).position(|line| is_delimiter(line))
        }
        _ => None,
    };
    let Some(closing) = closing.map(|index| index + 1) else {
        bail!("Front-matter não encontrado em {}", file.display());
    };
    let mut lines: Vec<String> = raw[1..closing]
        .iter()
        .map(|line| line.trim_end_matches(['\n', '\r']).to_string())
        .collect();
    edit(&mut lines);
    let mut out = String::from(raw[0]);
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    raw[closing..].iter().for_each(|line| out.push_str(line));
    fs::write(file, out)?;
    Ok(())
}

/// Status do ciclo de vida da spec, na ordem.
fn lifecycle(specs: &Specs) -> Result<Vec<String>> {
    [
        "draft",
        "refined",
        "approved",
        "planned",
        "implemented",
        "archived",
    ]
    .iter()
    .map(|name| specs.status(name))
    .collect()
}

/// A spec em andamento: a refinada, se existir, ou o rascunho. O rascunho é removido na
/// aprovação, e o aval gravado só nele se perderia.
fn find_spec_any(specs: &Specs, spec_id: &str) -> Result<Option<PathBuf>> {
    Ok(find_by_id(&specs.refined_dir()?, spec_id).or(find_by_id(&specs.draft_dir()?, spec_id)))
}

fn archived_spec(specs: &Specs, spec_id: &str) -> Result<Option<PathBuf>> {
    let file = specs.harness.path("archive")?.join(spec_id).join("spec.md");
    Ok(file.is_file().then_some(file))
}

fn autonomy_config(harness: &Harness) -> PathBuf {
    harness.config_file(AUTONOMY_CONFIG)
}

/// Impressão da regra de confiança: o SHA-256 de `config/autonomy.yml`, ou `padrao` sem ele.
fn rule_hash(harness: &Harness) -> String {
    fs::read(autonomy_config(harness))
        .map(|content| sha256_hex(&content))
        .unwrap_or_else(|_| DEFAULT_RULE.to_string())
}

/// Arquivo das decisões tomadas sob o aval: `<pai de paths.specs>/decisoes/<ID>.md`.
pub(crate) fn decisions_file(harness: &Harness, spec_id: &str) -> Result<PathBuf> {
    let specs_dir = harness.path("specs")?;
    let work = specs_dir.parent().unwrap_or(&specs_dir);
    Ok(work.join("decisoes").join(format!("{spec_id}.md")))
}

/// Decisões registradas desde `since` (a data do aval atual): as linhas numeradas da tabela
/// cuja data, no formato `AAAA-MM-DDTHH:MM:SSZ`, é igual ou posterior. 0 sem o arquivo.
pub(crate) fn decisions_count(harness: &Harness, spec_id: &str, since: &str) -> usize {
    let Ok(file) = decisions_file(harness, spec_id) else {
        return 0;
    };
    let content = fs::read_to_string(file).unwrap_or_default();
    markdown_table_rows(&content)
        .iter()
        .filter(|row| markdown_cell(row, 1).parse::<u64>().is_ok())
        .filter(|row| markdown_cell(row, 2).as_str() >= since)
        .count()
}

/// Limite de decisões por aval (`max_decisions`); 0 é sem limite, e vale 0 sem o arquivo ou a chave.
pub(crate) fn max_decisions(harness: &Harness) -> Result<u64> {
    let Ok(value) = config_get(&autonomy_config(harness), "max_decisions") else {
        return Ok(0);
    };
    match value.parse::<u64>() {
        Ok(limit) => Ok(limit),
        Err(_) => bail!(
            "max_decisions inválido em config/autonomy.yml: {value}; use um inteiro maior ou igual a 0"
        ),
    }
}

fn evidence_review(harness: &Harness) -> String {
    config_get(&autonomy_config(harness), "evidence_review")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_EVIDENCE_REVIEW.to_string())
}

/// Efeitos externos com `true` no grupo `external_effects`.
fn authorized_effects(harness: &Harness) -> Vec<String> {
    let content = fs::read_to_string(autonomy_config(harness)).unwrap_or_default();
    content
        .lines()
        .skip_while(|line| line.trim_end() != "external_effects:")
        .skip(1)
        .take_while(|line| {
            line.starts_with(' ') || line.trim().is_empty() || line.trim_start().starts_with('#')
        })
        .filter_map(|line| line.trim().split_once(':'))
        .filter(|(_, value)| value.split('#').next().unwrap_or_default().trim() == "true")
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

/// Estado do aval da spec, o aval (se houver) e o status atual da spec.
pub(crate) fn autonomy_state(
    harness: &Harness,
    spec_id: &str,
) -> Result<(AutonomyState, Option<Autonomy>, String)> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let archived_status = specs.status("archived")?;
    let file = match find_spec_any(&specs, spec_id)? {
        Some(file) => file,
        None => match archived_spec(&specs, spec_id)? {
            Some(archived) => {
                return Ok((
                    AutonomyState::Ended,
                    read_autonomy(&archived),
                    archived_status,
                ))
            }
            None => bail!("spec {spec_id} não encontrada"),
        },
    };
    let status = frontmatter_get(&file, "status").unwrap_or_default();
    let Some(autonomy) = read_autonomy(&file) else {
        return Ok((AutonomyState::Missing, None, status));
    };
    let cycle = lifecycle(&specs)?;
    let position = |value: &str| cycle.iter().position(|item| item == value);
    let state = if autonomy.revogado.is_some() {
        AutonomyState::Revoked
    } else if status == archived_status
        || matches!((position(&status), position(&autonomy.ate)), (Some(now), Some(end)) if now >= end)
    {
        AutonomyState::Ended
    } else if autonomy.regra != rule_hash(harness)
        || project_block(harness, &file, &autonomy).is_some()
    {
        AutonomyState::RuleChanged
    } else {
        let limit = max_decisions(harness)?;
        if limit > 0 && decisions_count(harness, spec_id, &autonomy.data) as u64 >= limit {
            AutonomyState::LimitReached
        } else {
            AutonomyState::Active
        }
    };
    Ok((state, Some(autonomy), status))
}

/// Specs de `draft/` e `refined/` com aval ativo, com o número de decisões do aval atual, pelo ID.
pub(crate) fn active_autonomies(harness: &Harness) -> Vec<(String, Autonomy, usize)> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let mut ids = BTreeSet::new();
    for dir in [specs.draft_dir(), specs.refined_dir()]
        .into_iter()
        .flatten()
    {
        for name in markdown_files(&dir) {
            if let Ok(id) = frontmatter_get(&dir.join(&name), "id") {
                ids.insert(id);
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| match autonomy_state(harness, &id) {
            Ok((AutonomyState::Active, Some(autonomy), _)) => {
                let count = decisions_count(harness, &id, &autonomy.data);
                Some((id, autonomy, count))
            }
            _ => None,
        })
        .collect()
}

/// Motivo pelo qual o projeto encerra o aval da spec filha, lendo o parent do arquivo.
fn project_block(harness: &Harness, file: &Path, autonomy: &Autonomy) -> Option<String> {
    let content = fs::read_to_string(file).unwrap_or_default();
    project::child_autonomy_block(
        harness,
        project::spec_parent(&content).as_deref(),
        autonomy.projeto.as_deref(),
    )
}

/// Confere o arquivo, o --ate, a trava do projeto e o aval ativo; devolve o arquivo, o status
/// atual e o aval anterior.
fn grant_checks(
    specs: &Specs,
    spec_id: &str,
    ate: &str,
) -> Result<(PathBuf, String, Option<Autonomy>)> {
    let archived_status = specs.status("archived")?;
    let file = find_spec_any(specs, spec_id)?;
    let status = file
        .as_deref()
        .map(|file| frontmatter_get(file, "status").unwrap_or_default());
    let Some(file) = file.filter(|_| status.as_deref() != Some(archived_status.as_str())) else {
        if archived_spec(specs, spec_id)?.is_some() || status.is_some() {
            bail!("a spec {spec_id} já terminou ({archived_status}); o aval vale de draft a implemented");
        }
        bail!("spec {spec_id} não encontrada");
    };
    let status = status.unwrap_or_default();
    let cycle = lifecycle(specs)?;
    let accepted = &cycle[..cycle.len() - 1];
    let Some(end) = accepted.iter().position(|item| item == ate) else {
        bail!(
            "--ate {ate} não é um status aceito; use um destes: {}",
            accepted.join(", ")
        );
    };
    if cycle
        .iter()
        .position(|item| *item == status)
        .is_none_or(|now| end <= now)
    {
        bail!("o --ate {ate} precisa vir depois do status atual; o status atual é {status}");
    }

    let harness = &specs.harness;
    let content = fs::read_to_string(&file).unwrap_or_default();
    if let Some(parent) = project::spec_parent(&content) {
        if let Some(project_status) = project::project_status(harness, &parent) {
            if project_status != "clear" {
                bail!("aval recusado para a {spec_id}: projeto não está clear ({parent} em {project_status}); o aval de uma spec filha vem pelo projeto: vostok project autonomy grant {parent}");
            }
        }
    }
    let (state, previous, _) = autonomy_state(harness, spec_id)?;
    if state == AutonomyState::Active {
        let previous_ate = previous.map(|autonomy| autonomy.ate).unwrap_or_default();
        bail!("a {spec_id} já está sob o aval até {previous_ate}; revogue antes com vostok spec autonomy revoke {spec_id}");
    }
    Ok((file, status, previous))
}

fn write_grant(
    harness: &Harness,
    file: &Path,
    status: String,
    previous: Option<Autonomy>,
    ate: &str,
    motivo: &str,
    projeto: Option<&str>,
) -> Result<Autonomy> {
    if let Some(previous) = previous {
        append_autonomy_history(file, &previous)?;
    }
    let autonomy = Autonomy {
        desde: status,
        ate: ate.to_string(),
        motivo: motivo.to_string(),
        data: utc_now(),
        regra: rule_hash(harness),
        projeto: projeto.map(str::to_string),
        revogado: None,
        revogado_motivo: None,
    };
    write_autonomy_block(file, &autonomy.block_lines())?;
    Ok(autonomy)
}

fn autonomy_grant(specs: &Specs, spec_id: &str, ate: &str, motivo: &str) -> Result<()> {
    let motivo = motivo.trim();
    if motivo.is_empty() {
        bail!("o aval precisa das palavras do usuário em --motivo");
    }
    let (file, status, previous) = grant_checks(specs, spec_id, ate)?;
    let autonomy = write_grant(&specs.harness, &file, status, previous, ate, motivo, None)?;
    println!(
        "Aval de condução autônoma gravado na {spec_id}: desde {}, até {ate}. Vale só para a {spec_id}.",
        autonomy.desde
    );
    Ok(())
}

/// Confere se o aval da spec filha pode ser gravado, sem gravar.
pub(crate) fn check_grant(harness: &Harness, spec_id: &str, ate: &str) -> Result<()> {
    let specs = Specs {
        harness: harness.clone(),
    };
    grant_checks(&specs, spec_id, ate).map(|_| ())
}

/// Grava o aval da spec filha dado pelo projeto, sem imprimir.
pub(crate) fn grant_from_project(
    harness: &Harness,
    spec_id: &str,
    ate: &str,
    motivo: &str,
    project_id: &str,
) -> Result<()> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let (file, status, previous) = grant_checks(&specs, spec_id, ate)?;
    write_grant(
        harness,
        &file,
        status,
        previous,
        ate,
        motivo,
        Some(project_id),
    )
    .map(|_| ())
}

fn revoke_block(file: &Path, mut autonomy: Autonomy, motivo: &str) -> Result<()> {
    autonomy.revogado = Some(utc_now());
    autonomy.revogado_motivo = Some(motivo.to_string());
    write_autonomy_block(file, &autonomy.block_lines())
}

/// Revoga o aval da spec filha só quando veio do projeto;  sem esse aval.
pub(crate) fn revoke_from_project(
    harness: &Harness,
    spec_id: &str,
    motivo: &str,
    project_id: &str,
) -> Result<bool> {
    let specs = Specs {
        harness: harness.clone(),
    };
    let Some(file) = find_spec_any(&specs, spec_id)? else {
        return Ok(false);
    };
    let Some(autonomy) = read_autonomy(&file)
        .filter(|aval| aval.revogado.is_none() && aval.projeto.as_deref() == Some(project_id))
    else {
        return Ok(false);
    };
    revoke_block(&file, autonomy, motivo)?;
    Ok(true)
}

fn autonomy_revoke(specs: &Specs, spec_id: &str, motivo: &str) -> Result<()> {
    let motivo = motivo.trim();
    if motivo.is_empty() {
        bail!("a revogação precisa das palavras do usuário em --motivo");
    }
    let file = find_spec_any(specs, spec_id)?;
    let current = file.as_deref().and_then(read_autonomy);
    let (Some(file), Some(autonomy)) = (file, current.filter(|aval| aval.revogado.is_none()))
    else {
        bail!("a {spec_id} não está sob o aval");
    };
    revoke_block(&file, autonomy, motivo)?;
    println!("Aval da {spec_id} revogado.");
    Ok(())
}

fn autonomy_status(specs: &Specs, spec_id: &str) -> Result<()> {
    let harness = &specs.harness;
    let (state, autonomy, status) = autonomy_state(harness, spec_id)?;
    let autonomy = autonomy.unwrap_or_default();
    match state {
        AutonomyState::Active => {
            let limit = match max_decisions(harness)? {
                0 => "sem limite".to_string(),
                limit => limit.to_string(),
            };
            let effects = authorized_effects(harness);
            let effects = if effects.is_empty() {
                "nenhum".to_string()
            } else {
                effects.join(", ")
            };
            println!(
                "A {spec_id} está sob o aval de condução autônoma: desde {}, até {}, dado em {}. Status atual: {status}.",
                autonomy.desde, autonomy.ate, autonomy.data
            );
            println!(
                "Decisões registradas: {}",
                decisions_count(harness, spec_id, &autonomy.data)
            );
            println!("Limite de decisões: {limit}");
            println!("Conferência das evidências: {}", evidence_review(harness));
            println!("Efeitos externos autorizados: {effects}");
            if let Some(project_id) = &autonomy.projeto {
                println!(
                    "Aval dado pelo projeto {project_id} (vostok project autonomy grant {project_id})."
                );
            }
            println!("O aval vale só para a {spec_id}.");
            return Ok(());
        }
        AutonomyState::Missing => {
            println!("A {spec_id} não está sob o aval de condução autônoma.");
            for (other, _, _) in active_autonomies(harness) {
                if other != spec_id {
                    println!("O aval ativo é da {other} e vale só para ela.");
                }
            }
        }
        AutonomyState::Revoked => println!(
            "O aval da {spec_id} foi revogado em {} (\"{}\"); só um novo grant, com as palavras do usuário, devolve a autonomia.",
            autonomy.revogado.unwrap_or_default(),
            autonomy.revogado_motivo.unwrap_or_default()
        ),
        AutonomyState::Ended => println!(
            "O aval da {spec_id} terminou: a spec chegou a {status} (até {}).",
            autonomy.ate
        ),
        AutonomyState::RuleChanged => {
            let project_reason = find_spec_any(specs, spec_id)?
                .and_then(|file| project_block(harness, &file, &autonomy));
            match project_reason {
                Some(reason) => println!(
                    "O aval da {spec_id} terminou com o projeto: {reason}; pergunte ao usuário antes de seguir."
                ),
                None => println!(
                    "A regra de confiança mudou desde o aval (config/autonomy.yml); pergunte ao usuário antes de seguir."
                ),
            }
        }
        AutonomyState::LimitReached => println!(
            "O aval da {spec_id} atingiu o limite de {} decisões (max_decisions em config/autonomy.yml); pergunte ao usuário antes de seguir: só um novo grant, com as palavras do usuário, abre outro ciclo.",
            max_decisions(harness)?
        ),
    }
    exit_failure()
}

/// Próximo passo da condução autônoma: o portão a dar ou a parada com o motivo.
enum Step {
    Gate { next: String, reason: String },
    Stop(String),
}

/// Uma tarefa da spec, só com o que o `next` precisa para escolher o portão.
struct TaskGate {
    id: String,
    status: String,
    closes_after: Vec<String>,
    wave: usize,
}

fn autonomy_next(specs: &Specs, spec_id: &str) -> Result<()> {
    match next_gate(specs, spec_id)? {
        Step::Gate { next, reason } => {
            let harness = &specs.harness;
            let (_, autonomy, _) = autonomy_state(harness, spec_id)?;
            let since = autonomy.map(|autonomy| autonomy.data).unwrap_or_default();
            if let Some(brake) = loops::brake_since(harness, spec_id, &since) {
                print!("{}", park_gate(specs, spec_id, &next, &brake, &since));
                return Ok(());
            }
            let found = count_gate(specs, spec_id, &next);
            if let Some(brake) = loops::brake_since(harness, spec_id, &since) {
                print!("{}", park_gate(specs, spec_id, &next, &brake, &since));
                return Ok(());
            }
            println!("Próximo: {next}");
            println!("Motivo: {reason}");
            print!(
                "{}",
                loops::block_for(harness, &Scope::Spec(spec_id.to_string()), &found)
            );
            Ok(())
        }
        Step::Stop(reason) => {
            println!("Parar: {reason}");
            exit_failure()
        }
    }
}

/// Calcula o próximo portão da spec sob o aval, só lendo arquivos.
fn next_gate(specs: &Specs, spec_id: &str) -> Result<Step> {
    let harness = &specs.harness;
    let (state, autonomy, status) = autonomy_state(harness, spec_id)?;
    let stop = match state {
        AutonomyState::Active => None,
        AutonomyState::Missing => {
            let mut reason = format!("a {spec_id} não está sob o aval");
            if let Some((other, _, _)) = active_autonomies(harness)
                .into_iter()
                .find(|(other, _, _)| other != spec_id)
            {
                reason.push_str(&format!("; o aval ativo é da {other} e vale só para ela."));
            }
            Some(reason)
        }
        AutonomyState::Revoked => Some(format!("o aval da {spec_id} foi revogado")),
        AutonomyState::Ended => Some(format!(
            "a {spec_id} chegou ao ate ({})",
            autonomy.map(|autonomy| autonomy.ate).unwrap_or_default()
        )),
        AutonomyState::RuleChanged => Some("a regra de confiança mudou desde o aval".to_string()),
        AutonomyState::LimitReached => {
            Some(format!("o aval da {spec_id} atingiu o limite de decisões"))
        }
    };
    if let Some(reason) = stop {
        return Ok(Step::Stop(reason));
    }

    let spec_gate = |skill: &str| Step::Gate {
        next: format!("{skill} {spec_id}"),
        reason: format!("a spec está em {status}"),
    };
    if status == specs.status("draft")? {
        return Ok(spec_gate("refine-spec"));
    }
    if status == specs.status("refined")? {
        return Ok(spec_gate("approve-spec"));
    }
    if status == specs.status("approved")? {
        let plan = harness.path("plans")?.join(format!("{spec_id}.md"));
        let skill = if plan.is_file() {
            "approve-plan"
        } else {
            "plan-tasks"
        };
        return Ok(spec_gate(skill));
    }
    if status == specs.status("planned")? {
        return task_gate(specs, spec_id);
    }
    Ok(Step::Stop(format!(
        "a {spec_id} está em {status}; nada a avançar sozinho"
    )))
}

/// Nome configurado de um status de tarefa (`status.<nome>` de `config/tasks.yml`).
fn task_status(harness: &Harness, name: &str) -> Result<String> {
    config_get(&harness.config_file("tasks.yml"), &format!("status.{name}"))
}

/// IDs de um campo de lista do estado da tarefa (`chave: [TASK-01, TASK-02]`).
fn task_ids(file: &Path, key: &str) -> Vec<String> {
    TaskDoc::at(file)
        .get(key)
        .unwrap_or_default()
        .replace(['[', ']'], "")
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// Tarefas da spec em ordem de ID, com a onda do estado ou, sem ela, a calculada pelas dependências.
fn spec_tasks(harness: &Harness, spec_id: &str) -> Result<Vec<TaskGate>> {
    let dir = harness.path("tasks")?.join(spec_id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = task_entries(&dir)?;
    let ids: Vec<String> = entries
        .iter()
        .map(|file| {
            let name = if file.is_dir() {
                file.file_name()
            } else {
                file.file_stem()
            };
            name.unwrap_or_default().to_string_lossy().to_string()
        })
        .collect();
    let computed = plan::waves(
        &ids.iter()
            .zip(&entries)
            .map(|(id, file)| (id.clone(), task_ids(file, "depends_on")))
            .collect::<Vec<_>>(),
    );
    Ok(ids
        .into_iter()
        .zip(&entries)
        .map(|(id, file)| {
            let doc = TaskDoc::at(file);
            let wave = doc
                .get("wave")
                .ok()
                .and_then(|wave| wave.parse().ok())
                .or_else(|| computed.get(&id).copied())
                .unwrap_or(1);
            TaskGate {
                status: doc.get("status").unwrap_or_default(),
                closes_after: task_ids(file, "closes_after"),
                wave,
                id,
            }
        })
        .collect())
}

/// Próximo portão de uma spec planejada, pela menor onda que ainda tem o que fazer.
fn task_gate(specs: &Specs, spec_id: &str) -> Result<Step> {
    let harness = &specs.harness;
    let tasks = spec_tasks(harness, spec_id)?;
    let [blocked, done, executed, validating, awaiting, pending, approved] = [
        "blocked",
        "done",
        "executed",
        "validating",
        "awaiting_review",
        "pending",
        "approved",
    ]
    .map(|name| task_status(harness, name));
    let (blocked, done, executed, validating, awaiting, pending, approved) = (
        blocked?,
        done?,
        executed?,
        validating?,
        awaiting?,
        pending?,
        approved?,
    );
    if let Some(task) = tasks.iter().find(|task| task.status == blocked) {
        return Ok(Step::Stop(format!(
            "a {} está bloqueada; a decisão é do usuário",
            task.id
        )));
    }

    let finishing = |task: &TaskGate| task.status == executed || task.status == validating;
    for task in tasks.iter().filter(|task| finishing(task)) {
        let missing = task
            .closes_after
            .iter()
            .find(|id| !tasks.iter().any(|other| &other.id == *id));
        if let Some(missing) = missing {
            return Ok(Step::Stop(format!(
                "a {} espera fechamento por {missing}, que não existe na {spec_id}",
                task.id
            )));
        }
    }

    let is_done = |id: &String| {
        tasks
            .iter()
            .any(|task| &task.id == id && task.status == done)
    };
    let closers_left = |task: &TaskGate| -> Vec<String> {
        task.closes_after
            .iter()
            .filter(|id| !is_done(id))
            .cloned()
            .collect()
    };
    let is_waiting = |task: &TaskGate| finishing(task) && !closers_left(task).is_empty();
    let mut waves: BTreeMap<usize, Vec<&TaskGate>> = BTreeMap::new();
    for task in &tasks {
        waves.entry(task.wave).or_default().push(task);
    }
    let owners = file_owners(harness, spec_id, &waves, &[&pending, &approved])?;
    let mut dirty: Option<Vec<String>> = None;
    let mut waiting: Vec<&TaskGate> = Vec::new();
    let mut idle = false;
    let step = 'waves: {
        for (wave, members) in waves {
            let ids_with = |status: &str| -> Vec<String> {
                members
                    .iter()
                    .filter(|task| task.status == status)
                    .map(|task| task.id.clone())
                    .collect()
            };
            if members
                .iter()
                .all(|task| task.status == done || is_waiting(task))
            {
                let dirty = match &dirty {
                    Some(dirty) => dirty,
                    None => dirty.insert(
                        changes::dirty_files(&specs.project_root()?)
                            .map(|files| files.into_iter().map(|(path, _)| path).collect())
                            .unwrap_or_default(),
                    ),
                };
                let mut uncommitted = BTreeSet::new();
                for task in &members {
                    for path in review::change_paths_of(harness, spec_id, &task.id)? {
                        if dirty.contains(&path) && owners.get(&path) == Some(&wave) {
                            uncommitted.insert(path);
                        }
                    }
                }
                if !uncommitted.is_empty() {
                    break 'waves Step::Gate {
                        next: format!("approve-commit {spec_id} onda {wave}"),
                        reason: format!(
                            "a onda {wave} terminou com arquivos sem commit: {}",
                            uncommitted.into_iter().collect::<Vec<_>>().join(", ")
                        ),
                    };
                }
                waiting.extend(members.iter().filter(|task| is_waiting(task)));
                continue;
            }

            if let Some(task) = members.iter().find(|task| {
                (task.status == executed || task.status == validating)
                    && task.closes_after.iter().all(is_done)
            }) {
                let reason = if task.status == validating {
                    format!("a {} está em validação; a finalização é retomada", task.id)
                } else {
                    format!("a {} foi executada", task.id)
                };
                break 'waves Step::Gate {
                    next: format!("finish-task {spec_id} {}", task.id),
                    reason,
                };
            }
            let awaiting_ids = ids_with(&awaiting);
            let by_coordinator = evidence_review(harness) == "coordenador";
            if let (true, Some(first)) = (by_coordinator, awaiting_ids.first()) {
                break 'waves Step::Gate {
                    next: format!("finish-task {spec_id} {first}"),
                    reason: format!(
                        "a {first} aguarda a conferência das evidências, que é do coordenador"
                    ),
                };
            }
            let pending_ids = ids_with(&pending);
            if !pending_ids.is_empty() {
                break 'waves Step::Gate {
                    next: format!("approve-task {spec_id} {}", pending_ids.join(" ")),
                    reason: format!("a onda {wave} tem tarefas pendentes de aprovação"),
                };
            }
            if !ids_with(&approved).is_empty() {
                break 'waves Step::Gate {
                    next: format!("execute-task {spec_id} onda {wave}"),
                    reason: format!("a onda {wave} tem tarefas aprovadas para executar"),
                };
            }
            if !awaiting_ids.is_empty() {
                break 'waves Step::Stop(format!(
                    "aguardando conferência do usuário: {}",
                    awaiting_ids.join(", ")
                ));
            }
            if let Some(task) = members
                .iter()
                .find(|task| task.status != done && !is_waiting(task))
            {
                idle = true;
                break 'waves Step::Stop(format!(
                    "a {} está em {}; nada a avançar sozinho",
                    task.id, task.status
                ));
            }
        }
        idle = true;
        Step::Stop(format!(
            "nenhum passo a dar: todas as tarefas da {spec_id} estão done"
        ))
    };

    let Some(first) = waiting.first() else {
        return Ok(step);
    };
    Ok(match step {
        Step::Gate { next, reason } => {
            let notes: Vec<String> = waiting
                .iter()
                .map(|task| waiting_note(task, &closers_left(task), &tasks))
                .collect();
            Step::Gate {
                next,
                reason: format!("{reason}; {}", notes.join("; ")),
            }
        }
        Step::Stop(_) if idle => Step::Stop(format!(
            "a {} espera fechamento por {}, e nenhuma onda seguinte tem o que fazer",
            first.id,
            join_pt(&closers_left(first))
        )),
        stop => stop,
    })
}

/// Frase da espera de fechamento: a tarefa, as que ela ainda espera e as ondas delas.
fn waiting_note(task: &TaskGate, closers: &[String], tasks: &[TaskGate]) -> String {
    let waves: BTreeSet<usize> = tasks
        .iter()
        .filter(|other| closers.contains(&other.id))
        .map(|other| other.wave)
        .collect();
    let verb = if closers.len() > 1 { "estão" } else { "está" };
    let place = if waves.len() > 1 {
        "nas ondas"
    } else {
        "na onda"
    };
    let waves: Vec<String> = waves.iter().map(usize::to_string).collect();
    format!(
        "a {} espera fechamento por {}, que {verb} {place} {}",
        task.id,
        join_pt(closers),
        join_pt(&waves)
    )
}

/// Junta itens em português: `A`, `A e B`, `A, B e C`.
fn join_pt(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [head @ .., last] => format!("{} e {last}", head.join(", ")),
    }
}

/// Onda dona de cada caminho do Mudar: a mais recente que o lista e já começou, para o
/// arquivo mudado por duas ondas não pedir de novo o commit da primeira.
fn file_owners(
    harness: &Harness,
    spec_id: &str,
    waves: &BTreeMap<usize, Vec<&TaskGate>>,
    not_started: &[&String],
) -> Result<BTreeMap<String, usize>> {
    let mut owners = BTreeMap::new();
    for (wave, members) in waves {
        let started = members
            .iter()
            .any(|task| !not_started.contains(&&task.status));
        if !started {
            continue;
        }
        for task in members {
            for path in review::change_paths_of(harness, spec_id, &task.id)? {
                owners.insert(path, *wave);
            }
        }
    }
    Ok(owners)
}

// --- Voltas da condução (SPEC-097) ---

const GATE_HISTORY_MIN: usize = 2;

/// Hash dos artefatos da etapa: a spec, o plano e os arquivos diretos de cada tarefa. As
/// subpastas das tarefas (como `evidence/`) ficam de fora pelo tamanho.
fn gate_artifacts_hash(specs: &Specs, spec_id: &str) -> String {
    let harness = &specs.harness;
    let mut files = Vec::new();
    if let Ok(Some(spec)) = find_spec_any(specs, spec_id) {
        files.push(spec);
    }
    if let Ok(plans) = harness.path("plans") {
        let plan = plans.join(format!("{spec_id}.md"));
        if plan.is_file() {
            files.push(plan);
        }
    }
    if let Ok(tasks) = harness.path("tasks") {
        for entry in direct_entries(&tasks.join(spec_id)) {
            if entry.is_dir() {
                files.extend(
                    direct_entries(&entry)
                        .into_iter()
                        .filter(|file| file.is_file()),
                );
            } else if entry.is_file() {
                files.push(entry);
            }
        }
    }
    files.sort();
    let mut buffer = Vec::new();
    for file in files {
        let Ok(content) = fs::read(&file) else {
            continue;
        };
        let relative = file.strip_prefix(&harness.root).unwrap_or(&file);
        buffer.extend_from_slice(relative.to_string_lossy().as_bytes());
        buffer.push(0);
        buffer.extend_from_slice(&content);
        buffer.push(0);
    }
    sha256_hex(&buffer)
}

fn direct_entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default()
}

/// Ciclos de ida e volta na cauda do histórico que alterna os dois últimos portões.
fn alternation_cycles(history: &[String]) -> u32 {
    let len = history.len();
    if len < 3 || history[len - 1] == history[len - 2] {
        return 0;
    }
    let (last, previous) = (&history[len - 1], &history[len - 2]);
    let tail = history
        .iter()
        .rev()
        .enumerate()
        .take_while(|(index, gate)| {
            let expected = if index % 2 == 0 { last } else { previous };
            *gate == expected
        })
        .count();
    ((tail - 1) / 2) as u32
}

/// A tarefa citada pelos dois portões, quando só uma; senão, os dois portões.
fn alternation_target(harness: &Harness, spec_id: &str, first: &str, second: &str) -> Target {
    let task_ids: Vec<String> = spec_tasks(harness, spec_id)
        .unwrap_or_default()
        .into_iter()
        .map(|task| task.id)
        .collect();
    let mut cited: Vec<&str> = Vec::new();
    for word in first.split_whitespace().chain(second.split_whitespace()) {
        if task_ids.iter().any(|id| id == word) && !cited.contains(&word) {
            cited.push(word);
        }
    }
    if let [task] = cited.as_slice() {
        return Target::Task(task.to_string());
    }
    let (a, b) = ordered(first, second);
    Target::Gate(format!("{a} e {b}"))
}

fn ordered<'a>(first: &'a str, second: &'a str) -> (&'a str, &'a str) {
    if first <= second {
        (first, second)
    } else {
        (second, first)
    }
}

/// Conta os sinais `portao-repetido` e `alternancia` do portão devolvido e grava o último portão.
fn count_gate(specs: &Specs, spec_id: &str, gate: &str) -> Vec<Loop> {
    let harness = &specs.harness;
    let scope = Scope::Spec(spec_id.to_string());
    let limits = loops::limits(harness);
    let mut counters = Counters::open(harness, &scope);
    let spec_target = Target::Spec(spec_id.to_string());

    let repeated_key = loops::counter_key(Signal::RepeatedGate, &spec_target);
    let repeated_signature = loops::signature(&[gate, &gate_artifacts_hash(specs, spec_id)]);
    let repeated = loops::observe(
        harness,
        &scope,
        Observation {
            signal: Signal::RepeatedGate,
            target: Target::Gate(gate.to_string()),
            count: counters.streak(&repeated_key, &repeated_signature),
            signature: repeated_signature,
            detail: "o mesmo portão, sem mudança nos artefatos".to_string(),
        },
    );

    let alternation_key = loops::counter_key(Signal::Alternation, &spec_target);
    let keep = limits
        .brake_at(Signal::Alternation)
        .map_or(GATE_HISTORY_MIN, |brake| 2 * brake as usize + 2);
    counters.push_history(&alternation_key, gate, keep);
    let history = counters.history(&alternation_key);
    let cycles = alternation_cycles(&history);
    let alternation = (cycles > 0)
        .then(|| {
            let (previous, last) = (&history[history.len() - 2], &history[history.len() - 1]);
            let (a, b) = ordered(previous, last);
            loops::observe(
                harness,
                &scope,
                Observation {
                    signal: Signal::Alternation,
                    target: alternation_target(harness, spec_id, previous, last),
                    signature: loops::signature(&[a, b]),
                    count: cycles,
                    detail: format!("ida e volta entre {previous} e {last}"),
                },
            )
        })
        .flatten();

    counters.set_text(loops::LAST_GATE_KEY, gate);
    counters.save();
    repeated.into_iter().chain(alternation).collect()
}

/// A última volta de cada par sinal e alvo desde `since`, na ordem da primeira aparição do par.
fn brake_summary(harness: &Harness, scope: &Scope, since: &str) -> Vec<Loop> {
    let mut summary: Vec<Loop> = Vec::new();
    for volta in loops::list(harness, scope)
        .into_iter()
        .filter(|volta| volta.date.as_str() >= since)
    {
        match summary
            .iter_mut()
            .find(|seen| seen.signal == volta.signal && seen.target == volta.target)
        {
            Some(seen) => *seen = volta,
            None => summary.push(volta),
        }
    }
    summary
}

/// Portão `parar-e-perguntar` do freio de emergência, com o motivo e o resumo das voltas do aval.
fn park_gate(specs: &Specs, spec_id: &str, gate: &str, brake: &Loop, since: &str) -> String {
    let harness = &specs.harness;
    let scope = Scope::Spec(spec_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    counters.set_text(
        loops::LAST_GATE_KEY,
        &format!("parar-e-perguntar {spec_id}"),
    );
    counters.save();
    let brake_at = loops::limits(harness)
        .brake_at(brake.signal)
        .unwrap_or(brake.count);
    format!(
        "Próximo: parar-e-perguntar {spec_id}\nMotivo: freio de emergência: {} em {} chegou a {} de {} (freio em {brake_at}); o portão seria {gate}\n{}",
        brake.signal.key(),
        brake.target,
        brake.count,
        brake.limit,
        loops::block_for(harness, &scope, &brake_summary(harness, &scope, since))
    )
}

// --- approve ---

fn find_approvable(specs: &Specs, spec_id: &str) -> Result<PathBuf> {
    let refined_dir = specs.refined_dir()?;
    match find_by_id(&refined_dir, spec_id) {
        Some(refined) => Ok(refined),
        None if find_by_id(&specs.draft_dir()?, spec_id).is_some() => {
            bail!("a spec {spec_id} ainda não foi refinada; só specs refinadas são aprovadas")
        }
        None => bail!(
            "spec refinada {spec_id} não encontrada em {}",
            refined_dir.display()
        ),
    }
}

/// Um impedimento por item. Vazio quando a spec pode ser aprovada.
fn approval_blockers(specs: &Specs, spec_id: &str, file: &Path) -> Result<Vec<String>> {
    let status = frontmatter_get(file, "status").unwrap_or_default();
    let refined_status = specs.status("refined")?;
    if status == specs.status("approved")? {
        return Ok(vec![format!("a spec {spec_id} já está aprovada")]);
    }
    if status != refined_status {
        return Ok(vec![format!(
            "a spec {spec_id} está com status '{status}'; só specs com status '{refined_status}' são aprovadas"
        )]);
    }

    let mut blockers: Vec<String> = refined_errors(specs, file)?
        .into_iter()
        .map(|error| format!("validação: {error}"))
        .collect();
    blockers.extend(
        open_pending(specs, file)?
            .into_iter()
            .map(|pending| format!("pendência aberta: {pending}")),
    );
    let stored = frontmatter_get(file, &specs.setting("content_hash_field")?).unwrap_or_default();
    if stored != content_hash(file)? {
        blockers.push(format!(
            "edição manual sem registro; registre-a com: vostok spec adjust record-manual {spec_id}"
        ));
    }
    Ok(blockers)
}

fn validate_approval(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_approvable(specs, spec_id)?;
    let blockers = approval_blockers(specs, spec_id, &refined)?;
    if !blockers.is_empty() {
        bail!(
            "a spec {spec_id} não pode ser aprovada:\n{}",
            blockers.join("\n")
        );
    }
    println!("Spec {spec_id} pode ser aprovada: {}", refined.display());
    Ok(())
}

fn approve(specs: &Specs, spec_id: &str) -> Result<()> {
    let refined = find_approvable(specs, spec_id)?;
    let blockers = approval_blockers(specs, spec_id, &refined)?;
    if !blockers.is_empty() {
        bail!(
            "a spec {spec_id} não pode ser aprovada; nada foi alterado:\n{}",
            blockers.join("\n")
        );
    }

    let changed = id_list_field(&refined, "changed_ids");
    if !changed.is_empty() {
        return reapprove(specs, spec_id, &refined, &changed);
    }

    let now = utc_now();
    let hash = frontmatter_get(&refined, &specs.setting("content_hash_field")?)?;
    record_approved_disk(specs, &refined)?;
    frontmatter_set(&refined, "status", &specs.status("approved")?)?;
    frontmatter_put(&refined, &specs.setting("approved_at_field")?, &now)?;
    frontmatter_put(&refined, &specs.setting("approved_hash_field")?, &hash)?;
    frontmatter_put(&refined, "updated_at", &now)?;
    record_status(&refined, &specs.status("approved")?)?;
    println!("Spec {spec_id} aprovada: {}", refined.display());

    // O rascunho só é removido depois de a aprovação estar gravada.
    let draft_dir = specs.draft_dir()?;
    match find_by_id(&draft_dir, spec_id) {
        Some(draft) => {
            if fs::remove_file(&draft).is_err() {
                bail!(
                    "a aprovação foi gravada, mas o rascunho não pôde ser removido; remova-o à mão: {}",
                    draft.display()
                );
            }
            println!("Rascunho removido: {}", draft.display());
        }
        None => println!(
            "Rascunho de {spec_id} não encontrado em {}; nada a remover.",
            draft_dir.display()
        ),
    }
    Ok(())
}

/// Reaprovação de uma spec com IDs mudados: volta a `planned` sem plano novo e trata as tarefas.
fn reapprove(specs: &Specs, spec_id: &str, refined: &Path, changed: &[String]) -> Result<()> {
    let now = utc_now();
    let planned = specs.status("planned")?;
    let hash = frontmatter_get(refined, &specs.setting("content_hash_field")?)?;
    record_approved_disk(specs, refined)?;
    frontmatter_set(refined, "status", &planned)?;
    frontmatter_put(refined, &specs.setting("approved_at_field")?, &now)?;
    frontmatter_put(refined, &specs.setting("approved_hash_field")?, &hash)?;
    frontmatter_put(refined, "updated_at", &now)?;
    record_status(refined, &planned)?;
    let result = crate::commands::task::apply_changed_ids(&specs.harness, spec_id, changed)?;
    frontmatter_put(refined, "changed_ids", "[]")?;
    if !result.done_only.is_empty() {
        let mut ids = id_list_field(refined, "extend_ids");
        for id in &result.done_only {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        frontmatter_put(refined, "extend_ids", &format!("[{}]", ids.join(", ")))?;
    }
    println!(
        "Spec {spec_id} aprovada de novo: status '{planned}', sem plano novo; IDs mudados: {}.",
        changed.join(", ")
    );
    let lists = [
        (
            "A detalhar de novo (voltaram a 'pending'; skill adjust-task)",
            &result.redo,
        ),
        (
            "Ajuste registrado nas tarefas em execução",
            &result.adjusted,
        ),
        ("Concluídas que cobrem os IDs, sem mudança", &result.done),
    ];
    for (label, ids) in lists.iter().filter(|(_, ids)| !ids.is_empty()) {
        println!("{label}: {}", ids.join(", "));
    }
    if lists.iter().all(|(_, ids)| ids.is_empty()) {
        println!(
            "Nenhuma tarefa cobre os IDs mudados ({}); nenhuma é refeita.",
            changed.join(", ")
        );
    }
    let needing_task: Vec<&str> = result
        .uncovered
        .iter()
        .chain(&result.done_only)
        .map(String::as_str)
        .collect();
    if !needing_task.is_empty() {
        println!(
            "IDs que pedem tarefa nova: {}; próximo passo: vostok plan extend {spec_id}",
            needing_task.join(", ")
        );
    }
    let harness = &specs.harness;
    let scope = Scope::Spec(spec_id.to_string());
    let target = Target::Gate("approve-spec".to_string());
    let mut counters = Counters::open(harness, &scope);
    let count = counters.tally(&loops::counter_key(Signal::ReopenedCycle, &target));
    counters.save();
    let loop_list: Vec<Loop> = loops::observe(
        harness,
        &scope,
        Observation {
            signal: Signal::ReopenedCycle,
            target,
            signature: loops::signature(&["approve-spec", spec_id]),
            count,
            detail: format!("a {spec_id} foi aprovada de novo depois de planejada"),
        },
    )
    .into_iter()
    .collect();
    print!("{}", loops::block_for(harness, &scope, &loop_list));
    Ok(())
}

// --- Caminhos e datas ---

/// Resolve `.` e `..` sem seguir links, como o `cd` do shell.
fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Data e hora atuais em UTC, no formato `AAAA-MM-DDTHH:MM:SSZ`.
fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let time = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

/// Dias desde 1970-01-01 para (ano, mês, dia), pelo algoritmo de Howard Hinnant.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::alternation_cycles;

    fn history(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn alternation_cycles_counts_round_trips() {
        for items in [
            &[][..],
            &["A"],
            &["A", "B"],
            &["A", "A", "A"],
            &["A", "B", "C"],
        ] {
            assert_eq!(alternation_cycles(&history(items)), 0, "{items:?}");
        }
        assert_eq!(alternation_cycles(&history(&["A", "B", "A"])), 1);
        assert_eq!(alternation_cycles(&history(&["A", "B", "A", "B", "A"])), 2);
        assert_eq!(
            alternation_cycles(&history(&["C", "A", "B", "A", "B", "A", "B", "A"])),
            3
        );
    }
}
