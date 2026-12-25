//! `vostok persona`: cria a persona do projeto pelo template e gera os subagentes dela (SPEC-114).

use std::collections::HashMap;
use std::fs;
use std::io::Read;

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use serde_json::{Map, Value};

use crate::commands::cycle::outcome::{Outcome, StopKind};
use crate::commands::question::yaml;
use crate::harness::Harness;
use crate::routing;
use crate::support::{clean_title, is_kebab_case, render, yaml_escape};

const TEMPLATE: &str = "persona/persona.md";
const DEFAULT_DIR: &str = "personas";
const CUSTOM_DIR: &str = "personas/custom";
/// A regra `-01` é fixa no template; as do YAML continuam a numeração.
const FIRST_EXTRA_RULE: usize = 2;
const TEXT_FIELDS: [(&str, &str); 3] = [
    ("titulo", "PERSONA_TITLE"),
    ("descricao", "PERSONA_DESCRIPTION"),
    ("foco", "PERSONA_FOCUS"),
];
const LIST_FIELDS: [(&str, &str); 5] = [
    ("responsabilidade", "PERSONA_DUTIES"),
    ("quando_atua", "PERSONA_WHEN"),
    ("entradas", "PERSONA_INPUTS"),
    ("saidas", "PERSONA_OUTPUTS"),
    ("limites", "PERSONA_LIMITS"),
];

#[derive(Debug, Subcommand)]
pub enum PersonaCommand {
    /// Grava a persona do projeto a partir do YAML da entrada padrão.
    Create {
        #[arg(value_name = "NOME")]
        name: String,
    },
    /// Gera os subagentes só da persona.
    Finalize {
        #[arg(value_name = "NOME")]
        name: String,
    },
}

pub fn run(command: PersonaCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        PersonaCommand::Create { name } => create(&harness, &name),
        PersonaCommand::Finalize { name } => finalize(&harness, &name),
    }
}

fn refuse<T>(next: &str, message: String) -> Result<T> {
    println!("Próximo: {next}");
    bail!(message)
}

fn create(harness: &Harness, name: &str) -> Result<()> {
    check_name(harness, name)?;
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("não foi possível ler o YAML da entrada padrão")?;
    let values = template_values(name, &input)?;
    let template_path = harness.path("templates")?.join(TEMPLATE);
    let template = fs::read_to_string(&template_path)
        .with_context(|| format!("não foi possível ler {}", template_path.display()))?;
    write_persona(harness, name, &render(&template, &values))?;
    println!("Persona gravada em {CUSTOM_DIR}/{name}.md");
    Outcome::new(format!("vostok persona finalize {name}"))
        .stopped(StopKind::Agent, "faltam os subagentes da persona")
        .finish(false)
}

fn check_name(harness: &Harness, name: &str) -> Result<()> {
    let next = format!("escolher outro nome e rodar vostok persona create {name}");
    if !is_kebab_case(name) {
        return refuse(&next, format!("nome inválido: '{name}'; use kebab-case"));
    }
    let default = format!("{DEFAULT_DIR}/{name}.md");
    if harness.root.join(&default).exists() {
        return refuse(
            &next,
            format!("'{name}' é uma persona padrão ({default}); escolha outro nome"),
        );
    }
    let custom = format!("{CUSTOM_DIR}/{name}.md");
    if harness.root.join(&custom).exists() {
        return refuse(
            &next,
            format!("a persona já existe em {custom}; escolha outro nome"),
        );
    }
    Ok(())
}

/// Valores das variáveis do template, ou a recusa com os campos obrigatórios que faltam.
fn template_values(name: &str, input: &str) -> Result<HashMap<&'static str, String>> {
    let next = format!("completar o YAML e rodar vostok persona create {name}");
    let fields = match yaml::parse(input) {
        Ok(Value::Object(fields)) => fields,
        Ok(_) => return refuse(&next, "o YAML da persona é um mapa de campos".to_string()),
        Err(error) => return refuse(&next, format!("{error:#}")),
    };
    let mut values = HashMap::new();
    let mut missing = Vec::new();
    for (field, variable) in TEXT_FIELDS {
        match text(fields.get(field)) {
            Some(value) => {
                values.insert(variable, value.to_string());
            }
            None => missing.push(field),
        }
    }
    for (field, variable) in LIST_FIELDS {
        match list(&fields, field) {
            Some(items) => {
                values.insert(variable, items.join("\n- "));
            }
            None => missing.push(field),
        }
    }
    if !missing.is_empty() {
        let missing = missing.join(", ");
        return refuse(
            &next,
            format!("campos obrigatórios ausentes no YAML: {missing}"),
        );
    }
    if let Err(error) = escape_texts(&mut values) {
        return refuse(&next, format!("{error:#}"));
    }
    values.insert("PERSONA_NAME", name.to_string());
    values.insert("PERSONA_EXTRA_RULES", extra_rules(name, &fields));
    Ok(values)
}

fn escape_texts(values: &mut HashMap<&'static str, String>) -> Result<()> {
    for (variable, value) in values.iter_mut() {
        match *variable {
            "PERSONA_TITLE" => *value = clean_title(value)?,
            "PERSONA_DESCRIPTION" => *value = yaml_escape(&clean_title(value)?),
            "PERSONA_FOCUS" => *value = value.trim_end_matches('.').to_string(),
            _ => {}
        }
    }
    Ok(())
}

fn text(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// Lista com ao menos um texto, e só textos não vazios contam.
fn list<'a>(fields: &'a Map<String, Value>, field: &str) -> Option<Vec<&'a str>> {
    let items: Vec<&str> = fields
        .get(field)?
        .as_array()?
        .iter()
        .filter_map(|item| text(Some(item)))
        .collect();
    (!items.is_empty()).then_some(items)
}

fn extra_rules(name: &str, fields: &Map<String, Value>) -> String {
    list(fields, "regras")
        .unwrap_or_default()
        .iter()
        .zip(FIRST_EXTRA_RULE..)
        .map(|(rule, number)| format!("\n[persona/{name}-{number:02}]: {rule}"))
        .collect()
}

fn write_persona(harness: &Harness, name: &str, content: &str) -> Result<()> {
    let dir = harness.root.join(CUSTOM_DIR);
    fs::create_dir_all(&dir)
        .with_context(|| format!("não foi possível criar {}", dir.display()))?;
    let path = dir.join(format!("{name}.md"));
    fs::write(&path, content).with_context(|| format!("não foi possível gravar {}", path.display()))
}

fn finalize(harness: &Harness, name: &str) -> Result<()> {
    if !is_kebab_case(name)
        || !harness
            .root
            .join(CUSTOM_DIR)
            .join(format!("{name}.md"))
            .is_file()
    {
        return refuse(
            &format!("vostok persona create {name}"),
            format!("persona não encontrada: {CUSTOM_DIR}/{name}.md"),
        );
    }
    let generated = routing::generate_persona(harness, name)?;
    for warning in &generated.warnings {
        println!("{warning}");
    }
    for file in &generated.files {
        println!("Arquivo gerado: {}", file.display());
    }
    for local in &generated.kept_locals {
        println!("Cópia guardada: {}", local.display());
    }
    if generated.files.is_empty() {
        println!("Nenhuma ferramenta registrada recebe subagentes.");
    }
    Outcome::new("responder ao usuário").finish(false)
}
