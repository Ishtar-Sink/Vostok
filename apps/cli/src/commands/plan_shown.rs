//! Versão do plano mostrado: as tarefas só são criadas do plano que o usuário viu.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use clap::Subcommand;

use super::shown_version::{print_version, require, version_of};

#[derive(Debug, Subcommand)]
pub enum ApproveCommand {
    /// Cria os arquivos das tarefas.
    CreateTasks {
        spec_id: String,
        /// Versão do plano impressa por `vostok plan validate`.
        #[arg(long)]
        version: Option<String>,
        /// Cria as tarefas sem histórias, com as ondas calculadas só pelas dependências.
        #[arg(long)]
        no_stories: bool,
    },
    /// Valida as tarefas criadas.
    Validate { spec_id: String },
    /// Marca a spec como planejada e remove o plano.
    MarkPlanned { spec_id: String },
}

/// Imprime a versão do arquivo do plano como ele está gravado, que é o que a aprovação lê.
pub fn print_plan_version(plan: &Path) -> Result<()> {
    let content =
        fs::read(plan).with_context(|| format!("não foi possível ler {}", plan.display()))?;
    print_version(&content);
    Ok(())
}

/// Recusa com código 1, antes de gravar qualquer tarefa, quando `given` não é a versão do plano.
pub fn require_plan_version(spec_id: &str, plan_content: &str, given: Option<&str>) -> Result<()> {
    let show_command = format!("vostok plan validate {spec_id}");
    require(&version_of(plan_content.as_bytes()), given, &show_command)
}
