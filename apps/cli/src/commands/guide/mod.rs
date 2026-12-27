//! Comandos que guiam as skills de spec, plano e projeto (SPEC-113).

pub(crate) mod after;
pub(crate) mod candidates;
pub(crate) mod finalize_next;
pub(crate) mod impact;
pub(crate) mod plan_graph;
pub(crate) mod plan_next;
pub(crate) mod project_next;
pub mod report;
pub(crate) mod spec_ids;
pub(crate) mod spec_next;

use anyhow::Result;
use clap::Subcommand;

use crate::harness::Harness;

/// `Próximo:` das consultas que não indicam ação.
pub(crate) const QUERY_DONE: &str = "nada a fazer: consulta concluída";

#[derive(Debug, Subcommand)]
pub enum SpecGuideCommand {
    /// Lista os itens em que a skill pode atuar, ou confere o item citado.
    Candidates {
        skill: String,
        spec_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o que um ajuste da spec muda nas tarefas, sem alterar nada.
    Impact {
        spec_id: String,
        /// IDs mudados, separados por vírgula; sem eles, os que já esperam a reaprovação.
        #[arg(long)]
        ids: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Lista os IDs da spec com a seção e as tarefas que os cobrem.
    Ids {
        spec_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o que falta e o próximo passo da spec, sem alterar nada.
    Next {
        spec_id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ProjectGuideCommand {
    /// Lista os itens em que a skill pode atuar, ou confere o item citado.
    Candidates {
        skill: String,
        project_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o que falta e o próximo passo do projeto, sem alterar nada.
    Next {
        project_id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PlanGuideCommand {
    /// Mostra as dependências, as ondas e a cobertura do plano.
    Graph {
        spec_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o que falta e o próximo passo do plano, sem alterar nada.
    Next {
        spec_id: String,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_spec(harness: &Harness, command: SpecGuideCommand) -> Result<()> {
    match command {
        SpecGuideCommand::Candidates {
            skill,
            spec_id,
            json,
        } => candidates::spec(harness, &skill, spec_id.as_deref())?.finish(json),
        SpecGuideCommand::Impact { spec_id, ids, json } => {
            impact::run(harness, &spec_id, ids.as_deref())?.finish(json)
        }
        SpecGuideCommand::Ids { spec_id, json } => {
            spec_ids::report(harness, &spec_id)?.finish(json)
        }
        SpecGuideCommand::Next { spec_id, json } => {
            spec_next::spec(harness, &spec_id)?.finish(json)
        }
    }
}

pub fn run_project(harness: &Harness, command: ProjectGuideCommand) -> Result<()> {
    match command {
        ProjectGuideCommand::Candidates {
            skill,
            project_id,
            json,
        } => candidates::project(harness, &skill, project_id.as_deref())?.finish(json),
        ProjectGuideCommand::Next { project_id, json } => {
            project_next::project(harness, &project_id)?.finish(json)
        }
    }
}

pub fn run_plan(harness: &Harness, command: PlanGuideCommand) -> Result<()> {
    match command {
        PlanGuideCommand::Graph { spec_id, json } => {
            plan_graph::report(harness, &spec_id)?.finish(json)
        }
        PlanGuideCommand::Next { spec_id, json } => {
            plan_next::plan(harness, &spec_id)?.finish(json)
        }
    }
}

pub(crate) fn joined_or_dash(items: &[String]) -> String {
    if items.is_empty() {
        return "-".to_string();
    }
    items.join(", ")
}
