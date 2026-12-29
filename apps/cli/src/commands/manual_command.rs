//! `vostok task manual`: mostra o roteiro dos casos com o andamento e registra anexo e resultado de
//! antes (SPEC-135, RF-05, RF-17).

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Error, Result};
use clap::Args;

use super::evidence_fields::evidence_lines;
use super::evidence_marks::{known_items, Mark, MarkItem, MarkItems, MarkList, Marks};
use super::manual_attachment::{max_bytes, receive, store};
use super::manual_case::{self, ManualCase};
use super::manual_progress::{Before, Case, Origin, Progress, Stage};
use super::manual_report::{cases, decision_of, tally, text};
use super::manual_rounds;
use super::quick::task_ref::joined;
use super::task::{is_valid_evidence_name, normalized_reason, status_of, EvidenceEntry, Tasks};
use crate::harness::Harness;

const NOTHING: &str = "; nada foi gravado";

#[derive(Debug, Args)]
pub struct ManualArgs {
    #[arg(value_name = "SPEC")]
    spec_id: String,
    #[arg(value_name = "TASK")]
    task_id: String,
    /// Caso a mostrar ou a registrar; sem ele, todos os da tarefa.
    #[arg(value_name = "EV-NN")]
    evidence: Option<String>,
    /// Anexa um arquivo ao caso.
    #[arg(long, value_name = "ARQUIVO", requires = "evidence", conflicts_with_all = ["before", "no_before"])]
    attach: Option<PathBuf>,
    /// Etapa do anexo: before ou after; sem a opção, after.
    #[arg(long, value_name = "ETAPA", requires = "attach", value_parser = stage_of)]
    stage: Option<Stage>,
    /// Marca o anexo como posto pelo agente.
    #[arg(long, requires = "attach")]
    from_agent: bool,
    /// Resultado de antes da mudança, nas palavras do usuário: a marca de cada item do 'Antes:'.
    #[arg(
        long,
        value_name = "A1:ok,A2:falhou",
        requires = "evidence",
        conflicts_with = "no_before",
        allow_hyphen_values = true
    )]
    before: Option<String>,
    /// Por que não há comparação com o antes, nas palavras do usuário.
    #[arg(
        long,
        value_name = "MOTIVO",
        requires = "evidence",
        allow_hyphen_values = true
    )]
    no_before: Option<String>,
    /// Devolve para teste um caso já aprovado, com o motivo, e guarda o resultado de agora como rodada anterior.
    #[arg(
        long,
        value_name = "MOTIVO",
        requires = "evidence",
        conflicts_with_all = ["attach", "before", "no_before"],
        allow_hyphen_values = true
    )]
    retest: Option<String>,
}

fn stage_of(text: &str) -> std::result::Result<Stage, String> {
    Stage::parse(text).ok_or_else(|| "use before ou after".to_string())
}

pub(crate) fn run(args: ManualArgs) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let file = tasks.find_task(&args.spec_id, &args.task_id)?;
    let writes = args.attach.is_some() || args.before.is_some() || args.no_before.is_some();
    match args.evidence.as_deref() {
        Some(given) if args.retest.is_some() => retest(&tasks, &file, &args, given),
        Some(given) if writes => write(&tasks, &file, &args, given),
        only => show(&tasks, &file, &args, only),
    }
}

fn show(tasks: &Tasks, file: &Path, args: &ManualArgs, only: Option<&str>) -> Result<()> {
    let id = match only {
        Some(given) => Some(cited(tasks, file, args, given)?.id),
        None => None,
    };
    let cases = cases(tasks, file)?;
    if cases.is_empty() {
        println!("A tarefa {} não tem caso de teste manual.", args.task_id);
        return Ok(());
    }
    let ids = joined(&args.spec_id, &args.task_id, " ");
    println!("### Teste manual: {ids}\n");
    println!("{}\n", text(&cases, id.as_deref()));
    println!("{}", tally(&cases).line());
    Ok(())
}

/// Evidência manual que o usuário citou, com o texto da tarefa de onde ela saiu.
struct Cited {
    id: String,
    /// `EV-NN arquivo`, citado nas mensagens.
    label: String,
    entry: EvidenceEntry,
    content: String,
}

fn cited(tasks: &Tasks, file: &Path, args: &ManualArgs, given: &str) -> Result<Cited> {
    let content = tasks.review_content(file)?;
    let (id, name) = tasks.resolve_evidence(&content, &args.task_id, given)?;
    let label = format!("{id} {name}");
    let manual = tasks.manual_kind();
    let mut entries = tasks.evidence_entries(&content)?.into_iter();
    let Some(entry) = entries.find(|entry| entry.name == name && entry.kind == manual) else {
        bail!("{label} não é um caso de teste manual{NOTHING}");
    };
    Ok(Cited {
        id,
        label,
        entry,
        content,
    })
}

fn retest(tasks: &Tasks, file: &Path, args: &ManualArgs, given: &str) -> Result<()> {
    let cited = cited(tasks, file, args, given)?;
    let reason = args.retest.as_deref().unwrap_or_default();
    let number = manual_rounds::retest(tasks, file, &cited.entry.name, reason)?;
    println!(
        "{} volta para teste (rodada {number} guardada).\nPeça o novo teste ao usuário: vostok task manual {} {}",
        cited.label,
        joined(&args.spec_id, &args.task_id, " "),
        cited.id
    );
    Ok(())
}

/// Caso que vai receber anexo ou resultado de antes.
struct Target<'a> {
    tasks: &'a Tasks,
    file: &'a Path,
    label: String,
    script: ManualCase,
    case: Case,
}

impl Target<'_> {
    fn requires_before(&self) -> Result<()> {
        if self.script.before.is_empty() {
            bail!(
                "{} não tem 'Antes:'; não há etapa de antes neste caso{NOTHING}",
                self.label
            );
        }
        Ok(())
    }

    fn update_before(&self, before: Before) -> Result<Option<&'static str>> {
        let change = |progress: &mut Progress| {
            progress.before = before;
            Ok(())
        };
        manual_rounds::begin_new_test(self.tasks, self.file, self.case.name())?;
        Ok(self.case.update(change)?.discarded)
    }
}

fn write(tasks: &Tasks, file: &Path, args: &ManualArgs, given: &str) -> Result<()> {
    let status = status_of(file);
    if tasks.status.closed(&status) {
        bail!(
            "a tarefa {} está com status '{status}'; o caso não recebe mais anexo nem resultado de antes{NOTHING}",
            args.task_id
        );
    }
    let cited = cited(tasks, file, args, given)?;
    let name = &cited.entry.name;
    if !is_valid_evidence_name(name) {
        bail!("nome de evidência inválido: '{name}'{NOTHING}");
    }
    let dir = tasks.evidence_dir(file)?;
    let section = tasks.subsection(&cited.content, "evidence_subsection")?;
    let target = Target {
        tasks,
        file,
        label: cited.label.clone(),
        script: manual_case::read(&evidence_lines(&section, name)),
        case: tasks.manual_case(&cited.content, &dir, name)?,
    };
    let (message, discarded) = if let Some(path) = &args.attach {
        refuse_decided(tasks, file, args, &cited)?;
        let limit = max_bytes(&tasks.harness.config_file("tasks.yml"))?;
        attach(&target, args, path, limit)?
    } else if let Some(marks) = &args.before {
        record_before(&target, marks)?
    } else {
        record_no_before(&target, args.no_before.as_deref().unwrap_or_default())?
    };
    println!("{}: {message}", target.label);
    if let Some(discarded) = discarded {
        println!("Aviso: {}: {discarded}.", target.label);
    }
    Ok(())
}

/// O que foi gravado e o aviso do que o roteiro novo descartou.
type Written = (String, Option<&'static str>);

/// O anexo mudaria a impressão do caso e derrubaria sem aviso a decisão do usuário.
fn refuse_decided(tasks: &Tasks, file: &Path, args: &ManualArgs, cited: &Cited) -> Result<()> {
    let dir = tasks.evidence_dir(file)?;
    let found = tasks.evidence_content(&cited.content, &dir, &cited.entry)?;
    let reviews = tasks.reviews(file, &cited.content)?;
    if decision_of(&reviews, &cited.entry.name, &found.hashes).is_none() {
        return Ok(());
    }
    bail!(
        "{} já tem resultado; o anexo o derrubaria. Com a resposta do usuário, retire-o com vostok task evidence {} --undo {} --motivo \"<motivo>\" e anexe de novo{NOTHING}",
        cited.label,
        joined(&args.spec_id, &args.task_id, " "),
        cited.id
    )
}

fn attach(target: &Target, args: &ManualArgs, path: &Path, limit: u64) -> Result<Written> {
    let stage = args.stage.unwrap_or(Stage::After);
    if stage == Stage::Before {
        target.requires_before()?;
    }
    if !path.is_file() {
        bail!("anexo não encontrado: {}{NOTHING}", path.display());
    }
    let origin = if args.from_agent {
        Origin::Agent
    } else {
        Origin::User
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut content = File::open(path)
        .with_context(|| format!("não foi possível ler {}{NOTHING}", path.display()))?;
    let incoming = receive(&target.case, &name, &mut content, limit)?;
    manual_rounds::begin_new_test(target.tasks, target.file, target.case.name())?;
    let (stored, discarded) = store(&target.case, incoming, stage, origin)?;
    let message = format!(
        "anexo {}/{} gravado, com a origem {}.",
        stage.folder(),
        stored.file,
        origin.as_str()
    );
    Ok((message, discarded))
}

fn record_before(target: &Target, text: &str) -> Result<Written> {
    target.requires_before()?;
    let marks = before_marks(text, &target.label, target.script.before.len())?;
    let message = format!("resultado de antes gravado: {}.", marks.cell());
    let before = Before {
        marks,
        missing_reason: String::new(),
    };
    Ok((message, target.update_before(before)?))
}

fn record_no_before(target: &Target, given: &str) -> Result<Written> {
    target.requires_before()?;
    let missing_reason = normalized_reason(given);
    if missing_reason.is_empty() {
        bail!("--no-before exige o motivo do usuário{NOTHING}");
    }
    let message =
        format!("sem comparação possível: {missing_reason}. O caso segue só com o depois.");
    let before = Before {
        marks: Marks::default(),
        missing_reason,
    };
    Ok((message, target.update_before(before)?))
}

/// Marcas do `--before`: uma para cada item do `Antes:`, e só dele.
fn before_marks(text: &str, label: &str, items: usize) -> Result<Marks> {
    let marks = Marks::parse_option(text).map_err(Error::msg)?;
    if marks.items().any(|item| item.list != MarkList::Before) {
        bail!("{label}: --before recebe só os itens do 'Antes:', como \"A1:ok\"{NOTHING}");
    }
    let expected = MarkItems {
        before: items,
        must: 0,
        edges: 0,
    };
    known_items(&marks, label, expected).map_err(Error::msg)?;
    let all = (1..=items).map(|number| MarkItem {
        list: MarkList::Before,
        number,
    });
    let (mut missing, mut blocked) = (Vec::new(), false);
    for item in all {
        match marks.mark_of(item) {
            None => missing.push(item.to_string()),
            Some(mark) => blocked |= mark == Mark::Blocked,
        }
    }
    if blocked {
        bail!("{label}: 'bloqueado' não é resultado de antes; sem como comparar, use --no-before \"<motivo do usuário>\"{NOTHING}");
    }
    if !missing.is_empty() {
        bail!(
            "{label}: marque cada item do 'Antes:'; sem marca: {}{NOTHING}",
            missing.join(", ")
        );
    }
    Ok(marks)
}
