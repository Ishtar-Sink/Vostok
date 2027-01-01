//! Definição da linha de comando.

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::commands::guide::after;
use crate::commands::{
    autonomy, bug, build, commit, context, decision, documents, export, finalize, hook, init,
    issue, loops, memory, metrics, painel, persona, plan, project, question, review, rules, skill,
    spec, story, suggest, task, update,
};

#[derive(Debug, Parser)]
#[command(
    name = "vostok",
    version,
    about = "Harness do Vostok para agentes de IA"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
    /// Palavras do usuário que liberam um portão fora do aval da tarefa.
    #[arg(
        long,
        global = true,
        value_name = "PALAVRAS",
        allow_hyphen_values = true
    )]
    pub pedido: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Carregamento de contexto para o agente.
    #[command(subcommand)]
    Context(context::ContextCommand),
    /// Hooks das ferramentas de agente.
    #[command(subcommand)]
    Hook(hook::HookCommand),
    /// Memória do projeto.
    #[command(subcommand)]
    Memory(memory::MemoryCommand),
    /// Regras do projeto e mapa de carregamento.
    #[command(subcommand)]
    Rules(rules::RulesCommand),
    /// Personas do projeto.
    #[command(subcommand)]
    Persona(persona::PersonaCommand),
    /// Specs.
    #[command(subcommand)]
    Spec(spec::SpecCommand),
    /// Projetos: iniciativas acima da spec.
    #[command(subcommand)]
    Project(project::ProjectCommand),
    /// Condução sob o aval por tarefa, spec ou projeto.
    #[command(subcommand)]
    Conduct(autonomy::conduct::ConductCommand),
    /// Decisões da condução autônoma, respostas do usuário e relatório da condução.
    #[command(subcommand)]
    Decision(decision::DecisionCommand),
    /// Perguntas ao usuário gravadas no arquivo do escopo.
    #[command(subcommand)]
    Question(question::QuestionCommand),
    /// Voltas do agente: registro, tetos e sugestão.
    #[command(subcommand)]
    Loops(loops::LoopsCommand),
    /// Medição de tokens, chamadas e tempo por tarefa e etapa da spec.
    #[command(subcommand)]
    Metrics(metrics::MetricsCommand),
    /// Planos de tarefas.
    #[command(subcommand)]
    Plan(plan::PlanCommand),
    /// Histórias de uma spec.
    #[command(subcommand)]
    Story(story::StoryCommand),
    /// Tarefas.
    #[command(subcommand)]
    Task(task::TaskCommand),
    /// Espaço das pastas de build: medição e limpeza.
    #[command(subcommand)]
    Build(build::BuildCommand),
    /// Commits liberados pelo usuário.
    #[command(subcommand)]
    Commit(commit::CommitCommand),
    /// Identidade visual dos documentos finais.
    #[command(subcommand)]
    Documents(documents::DocumentsCommand),
    /// Skills.
    #[command(subcommand)]
    Skill(skill::SkillCommand),
    /// Finalização de specs.
    #[command(subcommand)]
    Finalize(finalize::FinalizeCommand),
    /// Relato de defeitos do próprio harness.
    #[command(subcommand)]
    Bug(bug::BugCommand),
    /// Sugestões de melhoria e de recurso do próprio harness.
    #[command(subcommand)]
    Suggest(suggest::SuggestCommand),
    /// Issues do harness no GitHub: correções respondidas, estado e comentário.
    #[command(subcommand)]
    Issue(issue::IssueCommand),
    /// Revisão sem contexto de specs, planos e tarefas.
    #[command(subcommand)]
    Review(review::ReviewCommand),
    /// Instala o harness no projeto.
    Init(init::InitArgs),
    /// Atualiza o harness instalado.
    Update,
    /// Abre o painel local do harness da pasta no navegador.
    Painel(painel::PainelArgs),
    /// Projeto, spec ou tarefa avulsa em JSON, com todos os níveis abaixo.
    Export(export::ExportArgs),
}

pub fn run(cli: Cli) -> Result<()> {
    crate::output_budget::guard(outside_budget(&cli.command))?;
    let harness = crate::harness::Harness::from_current_dir().ok();
    if let Some(harness) = &harness {
        autonomy::gate_command::guard(harness, &cli.command, cli.pedido.as_deref())?;
    }
    let next = crate::commands::cycle::next::after(&cli.command);
    let guided = after::target(&cli.command);
    dispatch(cli.command, cli.pedido.as_deref())?;
    if let Some(next) = next {
        crate::commands::cycle::announce(&next);
    }
    if let (Some((level, id)), Some(harness)) = (guided, &harness) {
        after::announce(harness, level, &id);
    }
    Ok(())
}

fn dispatch(command: Command, pedido: Option<&str>) -> Result<()> {
    match command {
        Command::Context(command) => context::run(command),
        Command::Hook(command) => hook::run(command),
        Command::Memory(command) => memory::run(command),
        Command::Rules(command) => rules::run(command),
        Command::Persona(command) => persona::run(command),
        Command::Spec(command) => spec::run(command),
        Command::Project(command) => project::run(command),
        Command::Conduct(command) => autonomy::conduct::run(command),
        Command::Decision(command) => decision::run(command),
        Command::Question(command) => question::run(command),
        Command::Loops(command) => loops::run(command),
        Command::Metrics(command) => metrics::run(command),
        Command::Plan(command) => plan::run(command),
        Command::Story(command) => story::run(command, pedido),
        Command::Task(command) => task::run(command),
        Command::Build(command) => build::run(command),
        Command::Commit(command) => commit::run(command),
        Command::Documents(command) => documents::run(command),
        Command::Skill(command) => skill::run(command),
        Command::Finalize(command) => finalize::run(command),
        Command::Bug(command) => bug::run(command),
        Command::Suggest(command) => suggest::run(command),
        Command::Issue(command) => issue::run(command),
        Command::Review(command) => review::run(command),
        Command::Init(args) => init::run(args),
        Command::Update => update::run(),
        Command::Painel(args) => painel::run(args),
        Command::Export(args) => export::run(args),
    }
}

/// Hook, painel e init ficam fora do teto (RNF-05), e o `export` também, para o JSON sair inteiro; `context load`,
/// `task brief` e `task detail brief` se dividem em partes e nunca gravam o resto em arquivo (RN-03).
fn outside_budget(command: &Command) -> bool {
    matches!(
        command,
        Command::Hook(_)
            | Command::Painel(_)
            | Command::Init(_)
            | Command::Export(_)
            | Command::Context(_)
            | Command::Task(task::TaskCommand::Brief { .. })
            | Command::Task(task::TaskCommand::Detail(
                crate::commands::task_detail::DetailCommand::Brief { .. },
            ))
    )
}
