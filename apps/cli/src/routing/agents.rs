//! Definições de subagente das personas: todas na geração do roteamento, ou uma só no
//! `vostok persona finalize` (SPEC-114).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::{
    agent_targets, project_root, registered_tools, write_routing_file, AgentFormat, AgentTarget,
};
use crate::harness::Harness;
use crate::support::{config_list, frontmatter_get, yaml_escape};

const PERSONAS_DIR: &str = "personas";
const CUSTOM_PERSONAS_DIR: &str = "personas/custom";
/// O Coordenador é o chat principal e não vira subagente.
const COORDINATOR: &str = "coordenador";
/// Identifica os arquivos gerados e evita colisão com os agentes do projeto.
const AGENT_PREFIX: &str = "vostok-";

/// Persona especialista, lida do front-matter de `personas/<nome>.md`.
struct Persona {
    name: String,
    title: String,
    description: String,
}

/// Grava uma definição de subagente por persona especialista para cada ferramenta que as recebe;
/// uma versão diferente que já existia é guardada como `.local`, cujos caminhos são devolvidos.
pub(super) fn write_agents(
    harness: &Harness,
    root: &Path,
    redirect_dirs: &[String],
) -> Result<(Vec<PathBuf>, Vec<String>, Vec<String>)> {
    let targets = agent_targets(&registered_tools(redirect_dirs));
    if targets.is_empty() {
        return Ok((Vec::new(), Vec::new(), Vec::new()));
    }
    let (personas, conflicts) = personas(harness)?;
    let names: Vec<&str> = personas
        .iter()
        .map(|persona| persona.name.as_str())
        .collect();
    let (turns, warnings) = crate::models::max_turns(harness, &names);
    let mut locals = Vec::new();
    for (_, target) in targets {
        for (persona, turns) in personas.iter().zip(&turns) {
            let (_, local) = write_agent(root, target, persona, *turns)?;
            locals.extend(local);
        }
    }
    Ok((locals, conflicts, warnings))
}

/// Arquivos da geração dos subagentes de uma persona, relativos à raiz do projeto.
pub struct PersonaAgents {
    pub files: Vec<PathBuf>,
    pub kept_locals: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

/// Gera os subagentes só da persona `name`, sem tocar no resto do roteamento (SPEC-114, RF-03).
pub fn generate_persona(harness: &Harness, name: &str) -> Result<PersonaAgents> {
    let root = project_root(harness)?;
    let redirect_dirs = config_list(&harness.config_file("skills.yml"), "redirect_dirs")?;
    let (personas, _) = personas(harness)?;
    let Some(persona) = personas.iter().find(|persona| persona.name == name) else {
        bail!("persona não encontrada: personas/custom/{name}.md");
    };
    let (turns, warnings) = crate::models::max_turns(harness, &[name]);
    let mut generated = PersonaAgents {
        files: Vec::new(),
        kept_locals: Vec::new(),
        warnings,
    };
    for (_, target) in agent_targets(&registered_tools(&redirect_dirs)) {
        for turns in &turns {
            let (file, local) = write_agent(&root, target, persona, *turns)?;
            generated.files.push(file);
            generated
                .kept_locals
                .extend(local.map(|path| relative_to(&root, path)));
        }
    }
    Ok(generated)
}

fn relative_to(root: &Path, path: PathBuf) -> PathBuf {
    path.strip_prefix(root)
        .map(Path::to_path_buf)
        .unwrap_or(path)
}

/// Grava a definição da persona no destino da ferramenta; devolve o caminho relativo à raiz e o
/// `.local` guardado.
fn write_agent(
    root: &Path,
    target: &AgentTarget,
    persona: &Persona,
    turns: u32,
) -> Result<(PathBuf, Option<PathBuf>)> {
    let file = Path::new(target.dir).join(format!(
        "{AGENT_PREFIX}{}.{}",
        persona.name, target.extension
    ));
    let content = render_agent(&target.format, target.max_turns.then_some(turns), persona);
    let local = write_routing_file(&root.join(&file), &content)?;
    Ok((file, local))
}

/// Personas especialistas de `personas/` (sem o Coordenador) e de `personas/custom/`, em ordem
/// alfabética em cada pasta, e os nomes das customizadas recusadas por repetir o de uma padrão.
fn personas(harness: &Harness) -> Result<(Vec<Persona>, Vec<String>)> {
    let markdown = |dir: &str| -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(harness.root.join(dir)) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
            .collect();
        paths.sort();
        paths
    };
    let stem = |path: &PathBuf| path.file_stem().map(|s| s.to_string_lossy().into_owned());
    let defaults = markdown(PERSONAS_DIR);
    let reserved: Vec<String> = defaults.iter().filter_map(stem).collect();
    let mut conflicts = Vec::new();
    let mut paths: Vec<PathBuf> = defaults
        .into_iter()
        .filter(|path| path.file_stem().is_some_and(|stem| stem != COORDINATOR))
        .collect();
    for path in markdown(CUSTOM_PERSONAS_DIR) {
        match stem(&path) {
            Some(name) if reserved.contains(&name) => conflicts.push(name),
            _ => paths.push(path),
        }
    }
    let personas = paths
        .iter()
        .map(|path| {
            Ok(Persona {
                name: frontmatter_get(path, "name")?,
                title: frontmatter_get(path, "title")?,
                description: frontmatter_get(path, "description")?,
            })
        })
        .collect::<Result<Vec<Persona>>>()?;
    Ok((personas, conflicts))
}

/// Definição de subagente da persona no formato da ferramenta, com o modelo da sessão (escolhido no disparo, pelo perfil da tarefa); no Claude Code, com os turnos e as ferramentas da persona (agent_profiles).
fn render_agent(format: &AgentFormat, max_turns: Option<u32>, persona: &Persona) -> String {
    let name = &persona.name;
    let second_line = if name == "revisor" {
        "A mensagem do Coordenador manda rodar `vostok review brief <fluxo> <SPEC_ID> [TASK_ID...]`: rode só ele, siga o que ele imprime e devolva só a tabela de achados ou `Nenhum achado.`."
    } else {
        "Numa tarefa, a mensagem do Coordenador manda rodar `vostok task brief <SPEC_ID> <TASK_ID>`: rode só ele e siga o que ele imprime."
    };
    let instructions = format!(
        "Persona {} do harness Vostok, como subagente.\n\
         {second_line}\n\
         Em qualquer outro trabalho, antes de qualquer ação, execute `vostok context load --persona {name}` e siga a persona e o contexto carregados.\n\
         O que entregar e o modelo vêm da mensagem do Coordenador.\n",
        persona.title
    );
    // As aspas duplas do YAML e as strings básicas do TOML escapam `\` e `"` do mesmo jeito.
    let description = yaml_escape(&persona.description);
    match format {
        AgentFormat::Markdown => {
            let quoted: String = instructions
                .lines()
                .map(|line| format!("> {line}\n"))
                .collect();
            let turns = max_turns.map_or_else(String::new, |turns| {
                crate::agent_profiles::claude_code_fields(name, turns)
            });
            format!(
                "---\nname: {AGENT_PREFIX}{name}\ndescription: \"{description}\"\nmodel: inherit\n{turns}---\n\n{quoted}"
            )
        }
        AgentFormat::Toml => format!(
            "name = \"{AGENT_PREFIX}{name}\"\ndescription = \"{description}\"\ndeveloper_instructions = \"\"\"\n{instructions}\"\"\"\n"
        ),
    }
}
