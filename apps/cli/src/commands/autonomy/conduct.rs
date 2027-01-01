//! O comando `vostok conduct`: propõe, dá, conduz, consulta e revoga o aval de tarefa, história, spec ou projeto (SPEC-103).

use anyhow::Result;
use clap::Subcommand;

use super::grant::{self, GrantRequest};
use super::level::{self, Standing, Step};
use super::record::{Record, Target};
use super::run_gates::Context;
use super::store::{self, Write};
use super::{accept_stop, propose, run, run_stops, scope};
use crate::commands::loops::{self, Scope};
use crate::commands::spec::{self, Specs};
use crate::commands::{child_autonomy, short_output, task};
use crate::harness::Harness;
use crate::support::exit_failure;

const END_PREFIX: &str = "fim no ate: ";
const REASON_LABEL: &str = "Motivo: ";
const RULE_SHORT: usize = 12;
const NO_SCOPE: &str = "Sem escopo: não há escopo a propor (nenhuma tarefa em andamento, spec em andamento ou projeto em clear).";

#[derive(Debug, Subcommand)]
pub enum ConductCommand {
    /// Propõe o escopo do aval e imprime o plano com a versão.
    Propose {
        /// Projeto, spec, história (`SPEC-NNN/STO-NN`), tarefa (`SPEC-NNN/TASK-NN` ou `TASK-NN`); sem ID, lista os candidatos.
        id: Option<String>,
        /// Destino do aval; sem ele, o sugerido do nível.
        #[arg(long)]
        ate: Option<String>,
    },
    /// Grava o aval do plano confirmado pela versão.
    Grant {
        id: String,
        #[arg(long)]
        ate: String,
        /// Versão impressa pelo `propose`.
        #[arg(long)]
        versao: String,
        /// Palavras do usuário que dão o aval.
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
    /// Devolve o próximo passo da condução sob o aval.
    Next {
        id: String,
        /// Imprime o bloco das voltas por inteiro.
        #[arg(long)]
        detalhe: bool,
    },
    /// Executa os portões mecânicos do aval até precisar do agente ou do usuário.
    Run {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Diz se o aval está ativo; sai com 0 só com ele ativo.
    Status { id: String },
    /// Revoga o aval e os avais filhos.
    Revoke {
        id: String,
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
}

pub fn run(command: ConductCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        ConductCommand::Propose { id, ate } => {
            propose_command(&harness, id.as_deref(), ate.as_deref())
        }
        ConductCommand::Grant {
            id,
            ate,
            versao,
            motivo,
        } => grant_command(&harness, &id, &ate, &versao, &motivo),
        ConductCommand::Next { id, detalhe } => next_command(&harness, &id, detalhe),
        ConductCommand::Run { id, json } => run::run(&harness, &id, json),
        ConductCommand::Status { id } => status_command(&harness, &id),
        ConductCommand::Revoke { id, motivo } => revoke_command(&harness, &id, &motivo),
    }
}

fn kind_word(target: &Target) -> &'static str {
    match target {
        Target::Task { .. } => "tarefa",
        Target::Story { .. } => "história",
        Target::Spec(_) => "spec",
        Target::Project(_) => "projeto",
    }
}

fn stop(reason: &str) -> Result<()> {
    println!("Parar: {reason}");
    exit_failure()
}

fn pai_text(record: &Record) -> &str {
    record.pai.as_deref().unwrap_or("nenhum")
}

fn propose_command(harness: &Harness, id: Option<&str>, ate: Option<&str>) -> Result<()> {
    let target = match id {
        Some(id) => scope::resolve(harness, id)?,
        None => {
            let candidates = propose::candidates(harness)?;
            let Some(first) = candidates.first() else {
                println!("{NO_SCOPE}");
                exit_failure()
            };
            println!("Candidatos:");
            for (index, item) in candidates.iter().enumerate() {
                let suggested = if index == 0 { " (sugerida)" } else { "" };
                println!(
                    "{}. {} {} ({}) até {}{suggested}",
                    index + 1,
                    kind_word(&item.target),
                    item.target.id(),
                    item.status,
                    item.ate
                );
            }
            first.target.clone()
        }
    };
    let plan = propose::plan(harness, &target, ate)?;
    println!("Plano:");
    for line in propose::lines(&plan) {
        println!("{line}");
    }
    match active_record(harness, &target)? {
        Some(record) => println!(
            "Aval ativo: até {}; siga com vostok conduct run {}",
            record.ate,
            target.id()
        ),
        None => println!("Versão: {}", propose::version(&plan)),
    }
    Ok(())
}

fn active_record(harness: &Harness, target: &Target) -> Result<Option<Record>> {
    if level::standing(harness, target)? != Standing::Active {
        return Ok(None);
    }
    store::load(harness, target)
}

fn grant_command(harness: &Harness, id: &str, ate: &str, versao: &str, motivo: &str) -> Result<()> {
    let target = scope::resolve(harness, id)?;
    let request = GrantRequest {
        ate: ate.to_string(),
        motivo: motivo.to_string(),
        versao: Some(versao.to_string()),
    };
    let granted = grant::grant(harness, &target, &request)?;
    let record = &granted.record;
    println!(
        "Aval gravado: {} {id} desde {} até {}; pai: {}. Vale só para {id}.",
        target.level().as_str(),
        record.desde,
        record.ate,
        pai_text(record)
    );
    if matches!(target, Target::Project(_)) {
        let children = if granted.children.is_empty() {
            "nenhuma".to_string()
        } else {
            granted.children.join(", ")
        };
        println!("Specs filhas com aval: {children}.");
    }
    if let Some(line) = child_autonomy::skipped_line(&granted.skipped) {
        println!("{line}");
    }
    Ok(())
}

/// O fim do aval gravado pelo `next` fica como revogação com este prefixo no motivo.
pub(crate) fn recorded_end(record: Option<&Record>) -> Option<String> {
    let motivo = record?.revogado_motivo.as_deref()?;
    motivo.strip_prefix(END_PREFIX).map(str::to_string)
}

/// Texto do estado do aval que não está ativo; o fim, gravado ou no ato, vira "terminou".
fn standing_text(harness: &Harness, target: &Target, standing: &Standing) -> String {
    let id = target.id();
    if let Standing::Ended(reason) = standing {
        return format!("o aval de {id} terminou: {reason}");
    }
    let record = store::load(harness, target).ok().flatten();
    match (standing, recorded_end(record.as_ref())) {
        (Standing::Revoked, Some(reason)) => format!("o aval de {id} terminou: {reason}"),
        _ => standing.reason(&id),
    }
}

/// Grava o fim no próprio aval e nos filhos, com o mesmo motivo.
fn end_aval(harness: &Harness, target: &Target, reason: &str) -> Result<()> {
    let Some(record) = store::load(harness, target)?.filter(|record| !record.is_revoked()) else {
        return Ok(());
    };
    close(harness, target, record, &format!("{END_PREFIX}{reason}")).map(|_| ())
}

fn close(
    harness: &Harness,
    target: &Target,
    mut record: Record,
    motivo: &str,
) -> Result<Vec<String>> {
    let now = task::utc_now();
    record.revoke(&now, motivo);
    let mut writes = vec![Write::Replace(record)];
    let mut ids = Vec::new();
    for mut child in scope::descendants(harness, target)? {
        child.revoke(&now, motivo);
        ids.push(child.target.id());
        writes.push(Write::Replace(child));
    }
    store::save_all(harness, &writes)?;
    Ok(ids)
}

/// Revoga o aval e os avais filhos num só gravar; devolve os IDs dos filhos.
pub fn revoke(harness: &Harness, target: &Target, motivo: &str) -> Result<Vec<String>> {
    let motivo = motivo.trim();
    if motivo.is_empty() {
        anyhow::bail!("a revogação precisa das palavras do usuário em --motivo");
    }
    let Some(record) = revocable(harness, target)? else {
        anyhow::bail!("{} não está sob o aval", target.id());
    };
    close(harness, target, record, motivo)
}

/// O aval a revogar: o não revogado ou o com o fim no destino, que ainda deixa commit pendente.
pub(super) fn revocable(harness: &Harness, target: &Target) -> Result<Option<Record>> {
    let Some(record) = store::load(harness, target)? else {
        return Ok(None);
    };
    if !record.is_revoked() {
        return Ok(Some(record));
    }
    if recorded_end(Some(&record)).is_none() {
        return Ok(None);
    }
    let context = Context {
        harness,
        tasks: &task::Tasks::new(harness.clone())?,
        target,
        since: &record.data,
    };
    Ok(run_stops::reached_destination(&context, target)?.then_some(record))
}

fn revoke_command(harness: &Harness, id: &str, motivo: &str) -> Result<()> {
    let target = scope::resolve(harness, id)?;
    let children = revoke(harness, &target, motivo)?;
    let list = if children.is_empty() {
        "nenhum".to_string()
    } else {
        children.join(", ")
    };
    println!("Aval de {id} revogado; avais filhos revogados: {list}.");
    Ok(())
}

fn status_command(harness: &Harness, id: &str) -> Result<()> {
    let target = scope::resolve(harness, id)?;
    let standing = scope::effective_standing(harness, &target)?;
    if standing != Standing::Active {
        let text = standing_text(harness, &target, &standing);
        match text.strip_prefix("o aval de ") {
            Some(rest) if rest.contains(" terminou: ") => println!("O aval de {rest}"),
            _ => println!("Sem aval ativo: {text}"),
        }
        exit_failure()
    }
    let Some(record) = store::load(harness, &target)? else {
        anyhow::bail!("{id} não está sob o aval");
    };
    println!(
        "Aval ativo: {} {id} desde {} até {}; pai: {}; regra {}.",
        target.level().as_str(),
        record.desde,
        record.ate,
        pai_text(&record),
        record.regra.chars().take(RULE_SHORT).collect::<String>()
    );
    Ok(())
}

fn unreadable(id: &str, error: &anyhow::Error) -> String {
    format!("não foi possível ler {id}: {error:#}")
}

fn next_command(harness: &Harness, id: &str, detalhe: bool) -> Result<()> {
    let target = scope::resolve(harness, id)?;
    match conduct_step(harness, &target) {
        Ok(Step::Gate { next, reason }) => {
            let since = store::load(harness, &target)?.map(|record| record.data);
            let since = since.unwrap_or_default();
            let spec_id = gate_spec(&target, &next);
            let gate = Gate {
                spec_id: &spec_id,
                since: &since,
                next: &next,
                reason: &reason,
            };
            let specs = Specs {
                harness: harness.clone(),
            };
            print_gate(&specs, &gate, detalhe);
            Ok(())
        }
        Ok(Step::Stop(reason)) => accept_stop::emit(harness, &target, &reason),
        Err(error) => stop(&unreadable(id, &error)),
    }
}

/// Passo da condução do item: o fim no `ate` é gravado aqui, e qualquer estado diferente de ativo para.
pub(super) fn conduct_step(harness: &Harness, target: &Target) -> Result<Step> {
    let standing = scope::effective_standing(harness, target)?;
    match &standing {
        Standing::Active => Ok(level::next(harness, target)),
        Standing::Ended(reason) => {
            let mut text = standing_text(harness, target, &standing);
            if let Err(error) = end_aval(harness, target, reason) {
                text.push_str(&format!("; o fim não foi gravado: {error:#}"));
            }
            Ok(Step::Stop(text))
        }
        _ => Ok(Step::Stop(standing_text(harness, target, &standing))),
    }
}

/// A spec que conta as voltas do portão: a da tarefa ou da história, a própria spec ou a spec filha do projeto.
pub(super) fn gate_spec(target: &Target, next: &str) -> String {
    match target {
        Target::Task { spec, .. } | Target::Story { spec, .. } => spec.clone(),
        Target::Spec(id) => id.clone(),
        Target::Project(id) => next
            .split_whitespace()
            .nth(1)
            .map_or(id.clone(), str::to_string),
    }
}

/// O portão a imprimir: a spec que conta as voltas, o início do aval e o que vem a seguir.
pub(crate) struct Gate<'a> {
    pub spec_id: &'a str,
    pub since: &'a str,
    pub next: &'a str,
    pub reason: &'a str,
}

/// O portão aberto, com o bloco das voltas dele, ou o freio no lugar do portão.
pub(super) enum GateView {
    Open(String),
    Braked {
        /// Saída inteira do freio, como o `next` a imprime.
        text: String,
        reason: String,
        block: String,
    },
}

/// Conta as voltas do portão, entre as duas conferências do freio.
pub(super) fn gate_view(specs: &Specs, gate: &Gate) -> GateView {
    if let Some(view) = braked_view(specs, gate) {
        return view;
    }
    let found = spec::count_gate(specs, gate.spec_id, gate.next);
    braked_view(specs, gate).unwrap_or_else(|| {
        let scope = Scope::Spec(gate.spec_id.to_string());
        GateView::Open(loops::block_for(&specs.harness, &scope, &found))
    })
}

fn braked_view(specs: &Specs, gate: &Gate) -> Option<GateView> {
    let harness = &specs.harness;
    let brake = loops::brake_since(harness, gate.spec_id, gate.since)?;
    let text = short_output::park_gate(harness, gate.spec_id, gate.next, &brake, gate.since);
    let (_, after) = text.split_once(REASON_LABEL).unwrap_or_default();
    let (reason, block) = after.split_once('\n').unwrap_or((after, ""));
    Some(GateView::Braked {
        reason: reason.to_string(),
        block: block.to_string(),
        text,
    })
}

/// Imprime o portão, ou o freio das voltas no lugar dele; a saída é a mesma nos três níveis.
pub(crate) fn print_gate(specs: &Specs, gate: &Gate, detalhe: bool) {
    match gate_view(specs, gate) {
        GateView::Open(block) => print!(
            "{}",
            short_output::next_gate(gate.next, gate.reason, &block, detalhe)
        ),
        GateView::Braked { text, .. } => print!("{text}"),
    }
}
