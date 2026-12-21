//! Comandos `question`: as perguntas ao usuário gravadas no arquivo do escopo (SPEC-105).

pub mod answer;
mod depend;
mod emit;
pub mod format;
mod inherited;
mod list;
mod repeat;
mod show;
pub mod state;
pub mod store;
pub mod yaml;

use anyhow::{bail, Result};
use clap::{ArgGroup, Subcommand};

use self::answer::{AnswerRequest, Pick};
use self::store::QuestionFile;
use crate::commands::decision_answer::ensure_scope;
use crate::commands::metrics::cursors::inline_list;
use crate::harness::Harness;
use crate::support::{config_get, fail};

const ORIGINS: [&str; 2] = ["chat", "painel"];

#[derive(Debug, Subcommand)]
pub enum QuestionCommand {
    /// Grava a rodada de perguntas (YAML pela entrada padrão) no arquivo do escopo e imprime os Q-NN.
    Write {
        /// SPEC-NNN ou PRJ-NNN.
        scope: String,
    },
    /// Registra a resposta do usuário a uma pergunta, no arquivo do escopo e em work/decisoes/.
    #[command(group(ArgGroup::new("escolha").required(true).multiple(false).args(["opcao", "recomendada", "outro"])))]
    Answer {
        scope: String,
        /// ID da pergunta (Q-NN).
        id: String,
        /// Opção escolhida (A a E).
        #[arg(long)]
        opcao: Option<String>,
        /// Escolhe a opção recomendada.
        #[arg(long)]
        recomendada: bool,
        /// Resposta livre, no lugar das opções.
        #[arg(long, allow_hyphen_values = true)]
        outro: Option<String>,
        /// Comentário do usuário sobre a escolha.
        #[arg(long, allow_hyphen_values = true)]
        comentario: Option<String>,
        /// De onde veio a resposta.
        #[arg(long, default_value = "chat", value_parser = ORIGINS)]
        origem: String,
    },
    /// Mostra o estado de cada pergunta do escopo e a próxima sem resposta.
    List {
        scope: String,
        #[arg(long)]
        json: bool,
    },
    /// Imprime a pergunta em Markdown, para o chat.
    Show { scope: String, id: String },
    /// Sai com 0 quando a skill grava as perguntas no arquivo do escopo (questions.skills) e com 1 quando não.
    Enabled { skill: String },
}

pub fn run(command: QuestionCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        QuestionCommand::Write { scope } => write(&harness, &scope),
        QuestionCommand::Answer {
            scope,
            id,
            opcao,
            recomendada,
            outro,
            comentario,
            origem,
        } => {
            let (scope, id) = inherited::resolve(&harness, &scope, &id)?;
            let pick = match (&opcao, recomendada, &outro) {
                (Some(option), _, _) => Pick::Option(option),
                (_, true, _) => Pick::Recommended,
                (_, _, Some(text)) => Pick::Other(text),
                _ => bail!("escolha uma resposta: --opcao, --recomendada ou --outro"),
            };
            answer::run(
                &harness,
                AnswerRequest {
                    scope: &scope,
                    id: &id,
                    pick,
                    comment: comentario.as_deref().unwrap_or(""),
                    origin: &origem,
                },
            )
        }
        QuestionCommand::List { scope, json } => list::run(&harness, &scope, json),
        QuestionCommand::Show { scope, id } => show::run(&harness, &scope, &id),
        QuestionCommand::Enabled { skill } => enabled(&harness, &skill),
    }
}

fn write(harness: &Harness, scope: &str) -> Result<()> {
    let text = std::io::read_to_string(std::io::stdin())?;
    if text.trim().is_empty() {
        bail!("a rodada vem pela entrada padrão em YAML");
    }
    let is_project = ensure_scope(harness, scope)?;
    let mut round = format::parse_round(&text, is_project)?;
    for spec in round.drafts.iter().flat_map(|draft| &draft.specs) {
        ensure_scope(harness, spec)?;
    }
    let number = round.number;
    let mut file = QuestionFile::load(harness, scope)?;
    for repeated in repeat::split(&file, &mut round) {
        println!(
            "A pergunta \"{}\" já foi respondida na {} (resposta vigente: {}); não foi criada de novo.",
            repeated.title, repeated.id, repeated.current
        );
    }
    if round.drafts.is_empty() {
        println!("Nenhuma pergunta nova; o arquivo não mudou.");
        return Ok(());
    }
    let ids = file.append_round(round)?;
    file.save(harness)?;
    println!(
        "Rodada {number} gravada em work/perguntas/{scope}.yml: {}.",
        ids.join(", ")
    );
    Ok(())
}

fn enabled(harness: &Harness, skill: &str) -> Result<()> {
    let listed = config_get(&harness.config_file("main.yml"), "questions.skills")
        .map(|value| inline_list(&value))
        .unwrap_or_default();
    if listed.iter().any(|name| name == skill) {
        return Ok(());
    }
    fail(format!(
        "a skill {skill} não usa o arquivo de perguntas (questions.skills em config/main.yml)"
    ))
}
