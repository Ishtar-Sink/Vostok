pub(crate) mod arguments;
pub mod next;
pub mod outcome;

/// Comandos do ciclo da tarefa: cada tarefa seguinte acrescenta uma variante aqui, sem mexer no task.rs.
#[derive(Debug, clap::Subcommand)]
pub enum CycleCommand {}

pub fn run(command: CycleCommand) -> anyhow::Result<()> {
    match command {}
}

pub fn announce(next: &str) {
    print!("{}", outcome::Outcome::new(next).text());
}
