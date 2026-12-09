//! Ferramentas de cada persona e linhas de front-matter com os turnos já resolvidos nas definições de subagente do Claude Code (RF-24 a RF-26).
//! As regras continuam no task brief e no context load (RN-06).

const READ_TOOLS: &str = "Bash, Read, Grep, Glob";
const EDIT_TOOLS: &str = "Bash, Read, Grep, Glob, Edit, Write";

struct Profile {
    name: &'static str,
    tools: Option<&'static str>,
}

const PROFILES: &[Profile] = &[
    Profile {
        name: "revisor",
        tools: Some(READ_TOOLS),
    },
    Profile {
        name: "planejador",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "arquiteto",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "engenheiro",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "qa-lead",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "test-reviewer",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "desenvolvedor",
        tools: Some(EDIT_TOOLS),
    },
    Profile {
        name: "ui-ux-designer",
        tools: None,
    },
    Profile {
        name: "qa",
        tools: None,
    },
];

/// Linhas `maxTurns` (já resolvido em `models::max_turns`) e `tools` do front-matter; persona sem perfil herda as ferramentas da sessão (CB-11).
pub fn claude_code_fields(persona: &str, turns: u32) -> String {
    let profile = PROFILES.iter().find(|profile| profile.name == persona);
    let mut fields = format!("maxTurns: {turns}\n");
    if let Some(tools) = profile.and_then(|profile| profile.tools) {
        fields.push_str(&format!("tools: {tools}\n"));
    }
    fields
}
