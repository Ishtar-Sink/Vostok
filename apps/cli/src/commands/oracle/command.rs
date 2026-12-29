//! `vostok task oracle`: refaz a conferência das evidências e lista o que só a máquina aprovou, sem
//! rodar comando nem gravar.

use anyhow::{bail, Result};
use clap::Subcommand;
use serde_json::{json, Value};

use super::verdict::{Status, Verdict};
use super::{approved, evaluate, watch_list, Base};
use crate::commands::cycle::arguments::given;
use crate::commands::cycle::outcome::{Exit, Outcome, StopKind};
use crate::commands::quick::task_ref;
use crate::commands::task::{evidence_id, EvidenceEntry, TaskDoc, Tasks};
use crate::commands::test_results::TestMarks;

const CHECK_USAGE: &str = "uso: vostok task oracle check <SPEC_ID> <TASK_ID> [EV-NN...] [--json]";

#[derive(Debug, Subcommand)]
pub enum OracleCommand {
    /// Refaz a conferência das evidências pelos arquivos gravados, sem mudar nada.
    Check {
        spec_id: Option<String>,
        task_id: Option<String>,
        evidences: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Lista os prints aprovados só pela máquina que o usuário ainda não olhou e os recusados cuja tarefa concluída não reabriu.
    List {
        /// Spec ou tarefa avulsa; sem ID, todas.
        spec_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn run(tasks: &Tasks, command: OracleCommand) -> Result<()> {
    match command {
        OracleCommand::Check {
            spec_id,
            task_id,
            evidences,
            json,
        } => check(
            tasks,
            given(spec_id, task_id, CHECK_USAGE)?,
            &evidences,
            json,
        ),
        OracleCommand::List { spec_id, json } => watch_list::print(tasks, spec_id.as_deref(), json),
    }
}

fn check(
    tasks: &Tasks,
    (spec, task): (String, String),
    evidences: &[String],
    json: bool,
) -> Result<()> {
    let verdicts = verdicts(tasks, &spec, &task, evidences)?;
    let hint = tasks.version_hint(&tasks.find_task(&spec, &task)?, &spec)?;
    let report = Report::of(spec, task, verdicts, &hint);
    if json {
        return report.print_json();
    }
    report.print_lines()
}

pub(super) fn verdicts(
    tasks: &Tasks,
    spec: &str,
    task: &str,
    wanted: &[String],
) -> Result<Vec<Verdict>> {
    let file = tasks.find_task(spec, task)?;
    if let Some(refusal) = approved::check(tasks, &file)? {
        bail!(refusal);
    }
    let entries = tasks.evidence_entries(&TaskDoc::at(&file).text()?)?;
    let selected = selected(&entries, task, wanted)?;
    let kinds = tasks.evidence_kinds();
    let marks = TestMarks::read(&tasks.harness.config_file("tasks.yml"));
    let base = Base {
        dir: &tasks.evidence_dir(&file)?,
        task: &task_ref::joined(spec, task, " "),
        kinds: &kinds,
        marks: &marks,
    };
    selected
        .into_iter()
        .map(|(id, entry)| evaluate(&base, &id, entry))
        .collect()
}

/// Evidências pedidas com o ID de cada uma; sem pedido, todas.
fn selected<'e>(
    entries: &'e [EvidenceEntry],
    task: &str,
    wanted: &[String],
) -> Result<Vec<(String, &'e EvidenceEntry)>> {
    let all: Vec<(String, &EvidenceEntry)> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (evidence_id(index), entry))
        .collect();
    if let Some(unknown) = wanted
        .iter()
        .find(|id| all.iter().all(|(known, _)| known != *id))
    {
        let known: Vec<&str> = all.iter().map(|(id, _)| id.as_str()).collect();
        bail!(
            "a evidência {unknown} não existe em {task}; as da tarefa: {}",
            known.join(", ")
        );
    }
    Ok(all
        .into_iter()
        .filter(|(id, _)| wanted.is_empty() || wanted.contains(id))
        .collect())
}

type NextStep = (Option<StopKind>, Option<String>, String);

/// A reprovada pede o agente antes de o usuário conferir o resto.
fn next_step(spec: &str, task: &str, verdicts: &[Verdict], hint: &str) -> NextStep {
    let ids = task_ref::joined(spec, task, " ");
    let with = |status: Status| {
        verdicts
            .iter()
            .filter(move |verdict| verdict.resultado == status)
    };
    let refused: Vec<&str> = with(Status::Reprovou)
        .map(|verdict| verdict.evidencia.as_str())
        .collect();
    if !refused.is_empty() {
        return (
            Some(StopKind::Agent),
            Some(format!("evidências reprovadas: {}", refused.join(", "))),
            format!(
                "corrigir o que cada linha aponta e rodar vostok task evidence {ids} --antecipada"
            ),
        );
    }
    let human: Vec<String> = with(Status::Humano)
        .map(|verdict| format!("{}, {}", verdict.evidencia, verdict.label))
        .collect();
    if human.is_empty() {
        return (None, None, format!("vostok task status {spec}"));
    }
    (
        Some(StopKind::User),
        Some(format!(
            "aguardando conferência do usuário: {task} ({})",
            human.join("; ")
        )),
        format!("mostrar as evidências ao usuário e rodar vostok task evidence {ids} --reviewed <EV-NN>{hint} ou --rejected <EV-NN> --motivo \"...\""),
    )
}

struct Report {
    spec: String,
    tarefa: String,
    evidencias: Vec<Verdict>,
    proximo: String,
    parar: Option<String>,
    stop: Option<StopKind>,
}

impl Report {
    fn of(spec: String, task: String, verdicts: Vec<Verdict>, hint: &str) -> Report {
        let (stop, parar, proximo) = next_step(&spec, &task, &verdicts, hint);
        Report {
            spec,
            tarefa: task,
            evidencias: verdicts,
            proximo,
            parar,
            stop,
        }
    }

    fn outcome(&self) -> Outcome {
        let outcome = Outcome::new(self.proximo.clone());
        match (self.stop, &self.parar) {
            (Some(kind), Some(reason)) => outcome.stopped(kind, reason.clone()),
            _ => outcome,
        }
    }

    fn json(&self) -> Value {
        let verdicts: Vec<Value> = self.evidencias.iter().map(Verdict::json).collect();
        json!({
            "spec": self.spec,
            "tarefa": self.tarefa,
            "evidencias": verdicts,
            "proximo": self.proximo,
            "parar": self.parar,
        })
    }

    fn print_json(&self) -> Result<()> {
        println!("{}", serde_json::to_string_pretty(&self.json())?);
        match self.outcome().code() {
            0 => Ok(()),
            code => Err(anyhow::Error::new(Exit(code))),
        }
    }

    fn print_lines(&self) -> Result<()> {
        for verdict in &self.evidencias {
            let head = format!("{} {}", verdict.evidencia, verdict.arquivo);
            if verdict.problems.is_empty() {
                println!("{head}: passou ({}).", verdict.oraculo.name());
            }
            for problem in &verdict.problems {
                println!("{head}: {problem}");
            }
        }
        self.outcome().finish(false)
    }
}
