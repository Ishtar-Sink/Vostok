pub(crate) mod advance;
mod advance_steps;
pub(crate) mod ahead_gate;
pub(crate) mod arguments;
pub(crate) mod batch_plan;
pub mod commit_message;
pub mod commit_plan;
pub mod commit_run;
pub mod next;
pub mod outcome;
pub mod proof;
pub(crate) mod scope_paths;
pub(crate) mod wave_advance;
mod wave_advance_out;
pub(crate) mod wave_close;
mod wave_close_out;
mod wave_plan;
mod wave_show;

/// Comandos do ciclo da tarefa: cada tarefa seguinte acrescenta uma variante aqui, sem mexer no task.rs.
#[derive(Debug, clap::Subcommand)]
pub enum CycleCommand {
    /// Cria a tarefa avulsa QT-NNN, sem spec e sem plano.
    New {
        #[arg(value_name = "TÍTULO")]
        title: String,
        /// O que foi pedido, nas palavras do usuário.
        #[arg(long, value_name = "PEDIDO", allow_hyphen_values = true)]
        request: String,
    },
    /// Promove a tarefa avulsa a um rascunho de spec; exige --pedido.
    Promote {
        #[arg(value_name = "QT")]
        id: String,
        /// Por que a avulsa vira spec.
        #[arg(long, value_name = "PORQUÊ", allow_hyphen_values = true)]
        reason: Option<String>,
    },
    /// Aceita um arquivo mudado fora de "Mudar", com o motivo do usuário.
    AcceptPath {
        #[arg(value_name = "SPEC")]
        spec: String,
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(value_name = "CAMINHO")]
        path: String,
        #[arg(long, value_name = "PALAVRAS", allow_hyphen_values = true)]
        motivo: String,
    },
    /// Roda as etapas que faltam na finalização da tarefa e para na primeira que precisa do agente ou do usuário.
    Advance {
        #[arg(value_name = "SPEC")]
        spec: String,
        #[arg(value_name = "TASK")]
        task: String,
        #[arg(long)]
        json: bool,
    },
    /// Mostra o roteiro dos casos de teste manual com o andamento, ou registra anexo e resultado de antes.
    Manual(crate::commands::manual_command::ManualArgs),
    /// Subtarefas da tarefa: a lista, a falha antes do código e o acerto depois.
    #[command(subcommand)]
    Subtask(crate::commands::subtask::SubtaskCommand),
    /// Plano da execução de uma onda.
    #[command(subcommand)]
    Wave(WaveCommand),
    /// Proposta e aplicação dos commits calculados pelas tarefas concluídas.
    #[command(subcommand)]
    Commit(ProposalCommand),
}

/// Subcomandos de `vostok task commit`.
#[derive(Debug, clap::Subcommand)]
pub enum ProposalCommand {
    /// Calcula os commits pelas tarefas concluídas e imprime a versão da proposta.
    Propose {
        spec: String,
        tasks: Vec<String>,
        #[arg(long, conflicts_with = "tasks")]
        onda: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    /// Faz um commit da proposta guardada, com a mensagem pela entrada padrão.
    Apply {
        spec: String,
        tasks: Vec<String>,
        #[arg(long, conflicts_with = "tasks")]
        onda: Option<u32>,
        #[arg(long)]
        commit: usize,
        #[arg(long)]
        versao: String,
        #[arg(long)]
        json: bool,
    },
    /// Grava na tarefa a mensagem de commit recebida pela entrada padrão.
    Message {
        #[arg(value_name = "SPEC")]
        spec: String,
        #[arg(value_name = "TASK")]
        task: String,
    },
}

/// Subcomandos de `vostok task wave`.
#[derive(Debug, clap::Subcommand)]
pub enum WaveCommand {
    /// Finaliza num só pedido as tarefas prontas da onda, na ordem das esperas, e reúne as decisões do usuário.
    Advance {
        spec_id: String,
        wave: u32,
        #[arg(long)]
        json: bool,
    },
    /// Fecha a execução da onda: verificação de cada tarefa, personas after_check e evidências antecipadas.
    Close {
        spec_id: String,
        wave: u32,
        #[arg(long)]
        json: bool,
    },
    /// Tarefas executáveis da onda, grupos em sequência, modelo e comandos de início.
    Show {
        spec_id: String,
        wave: Option<u32>,
        #[arg(long)]
        json: bool,
    },
}

pub fn run(command: CycleCommand) -> anyhow::Result<()> {
    match command {
        CycleCommand::New { title, request } => crate::commands::quick::new::run(&title, &request),
        CycleCommand::Promote { id, reason } => crate::commands::quick::promote::run(
            &id,
            reason.as_deref().unwrap_or_default(),
            advance::pedido_of_process().as_deref(),
        ),
        CycleCommand::AcceptPath {
            spec,
            task,
            path,
            motivo,
        } => scope_paths::accept(&spec, &task, &path, &motivo),
        CycleCommand::Advance { spec, task, json } => advance::run(&spec, &task, json),
        CycleCommand::Manual(args) => crate::commands::manual_command::run(args),
        CycleCommand::Subtask(command) => crate::commands::subtask::run(command),
        CycleCommand::Wave(WaveCommand::Advance {
            spec_id,
            wave,
            json,
        }) => wave_advance::run(&spec_id, wave, json),
        CycleCommand::Wave(WaveCommand::Close {
            spec_id,
            wave,
            json,
        }) => wave_close::run(&spec_id, wave, json),
        CycleCommand::Wave(WaveCommand::Show {
            spec_id,
            wave,
            json,
        }) => wave_show::run(&spec_id, wave, json),
        CycleCommand::Commit(command) => run_commit(command),
    }
}

fn run_commit(command: ProposalCommand) -> anyhow::Result<()> {
    match command {
        ProposalCommand::Propose {
            spec,
            tasks,
            onda,
            json,
        } => commit_run::propose(&spec, &commit_plan::Selection { tasks, wave: onda }, json),
        ProposalCommand::Apply {
            spec,
            tasks,
            onda,
            commit,
            versao,
            json,
        } => {
            let request = commit_run::Request {
                selection: commit_plan::Selection { tasks, wave: onda },
                commit,
                version: versao,
            };
            commit_run::apply(&spec, &request, json)
        }
        ProposalCommand::Message { spec, task } => commit_message::record(&spec, &task),
    }
}

pub fn announce(next: &str) {
    print!("{}", outcome::Outcome::new(next).text());
}
