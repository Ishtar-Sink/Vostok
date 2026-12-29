//! `vostok task manual`: mostra o roteiro dos casos com o andamento e registra anexo e resultado de
//! antes (SPEC-135, RF-05, RF-17).

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Error, Result};
use clap::Args;

use super::evidence_marks::{known_items, Mark, MarkItem, MarkItems, MarkList, Marks};
use super::manual_attachment::max_bytes;
use super::manual_progress::{Before, Origin, Stage};
use super::manual_report::{cases, tally, text};
use super::manual_rounds;
use super::manual_target::{cited, open, require_open, Saved, Target, WriteError};
use super::quick::task_ref::joined;
use super::task::{normalized_reason, Tasks};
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
        Some(given) => Some(cited(tasks, file, given)?.id),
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

fn retest(tasks: &Tasks, file: &Path, args: &ManualArgs, given: &str) -> Result<()> {
    let cited = cited(tasks, file, given)?;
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

fn write(tasks: &Tasks, file: &Path, args: &ManualArgs, given: &str) -> Result<()> {
    require_open(tasks, file)?;
    let target = open(tasks, file, given)?;
    let (message, saved) = if let Some(path) = &args.attach {
        target
            .require_undecided()
            .map_err(|error| undo_hint(error, args, &target.cited.id))?;
        attach(&target, args, path)?
    } else if let Some(marks) = &args.before {
        record_before(&target, marks)?
    } else {
        record_no_before(&target, args.no_before.as_deref().unwrap_or_default())?
    };
    println!("{}: {message}", target.cited.label);
    if let Some(discarded) = saved.discarded {
        println!("Aviso: {}: {discarded}.", target.cited.label);
    }
    Ok(())
}

/// A frase do que foi gravado e o que a gravação levou junto.
type Written = (String, Saved);

/// No terminal, o caso já decidido traz o comando que retira a decisão.
fn undo_hint(error: WriteError, args: &ManualArgs, id: &str) -> Error {
    let WriteError::Decided(label) = error else {
        return error.into();
    };
    anyhow!(
        "{label} já tem resultado; o anexo o derrubaria. Com a resposta do usuário, retire-o com vostok task evidence {} --undo {id} --motivo \"<motivo>\" e anexe de novo{NOTHING}",
        joined(&args.spec_id, &args.task_id, " ")
    )
}

fn attach(target: &Target, args: &ManualArgs, path: &Path) -> Result<Written> {
    let limit = max_bytes(&target.tasks.harness.config_file("tasks.yml"))?;
    let stage = args.stage.unwrap_or(Stage::After);
    if stage == Stage::Before {
        target.require_before()?;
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
    let incoming = target.receive(&name, &mut content, limit)?;
    let (stored, saved) = target.attach(incoming, stage, origin)?;
    let message = format!(
        "anexo {}/{} gravado, com a origem {}.",
        stage.folder(),
        stored.file,
        origin.as_str()
    );
    Ok((message, saved))
}

fn record_before(target: &Target, text: &str) -> Result<Written> {
    target.require_before()?;
    let marks = before_marks(text, &target.cited.label, target.items.before)?;
    let message = format!("resultado de antes gravado: {}.", marks.cell());
    let before = Before {
        marks,
        missing_reason: String::new(),
    };
    Ok((message, target.set_before(before)?))
}

fn record_no_before(target: &Target, given: &str) -> Result<Written> {
    target.require_before()?;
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
    Ok((message, target.set_before(before)?))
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
