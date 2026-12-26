//! Comandos que guiam as skills de spec, plano e projeto (SPEC-113).

pub(crate) mod candidates;
pub mod report;

use anyhow::Result;
use clap::Subcommand;

use crate::harness::Harness;

#[derive(Debug, Subcommand)]
pub enum SpecGuideCommand {
    /// Lista os itens em que a skill pode atuar, ou confere o item citado.
    Candidates {
        skill: String,
        spec_id: Option<String>,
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
}

pub fn run_spec(harness: &Harness, command: SpecGuideCommand) -> Result<()> {
    match command {
        SpecGuideCommand::Candidates {
            skill,
            spec_id,
            json,
        } => candidates::spec(harness, &skill, spec_id.as_deref())?.finish(json),
    }
}

pub fn run_project(harness: &Harness, command: ProjectGuideCommand) -> Result<()> {
    match command {
        ProjectGuideCommand::Candidates {
            skill,
            project_id,
            json,
        } => candidates::project(harness, &skill, project_id.as_deref())?.finish(json),
    }
}
