//! Ferramentas e turnos de cada persona nas definições de subagente do Claude Code (RF-24 a RF-26).
//! As regras continuam no task brief e no context load (RN-06).

const READ_TOOLS: &str = "Bash, Read, Grep, Glob";
const EDIT_TOOLS: &str = "Bash, Read, Grep, Glob, Edit, Write";
const DEFAULT_TURNS: u32 = 30;
const LONG_TURNS: u32 = 60;

struct Profile {
    name: &'static str,
    tools: Option<&'static str>,
    max_turns: u32,
}

const PROFILES: &[Profile] = &[
    Profile {
        name: "revisor",
        tools: Some(READ_TOOLS),
        max_turns: DEFAULT_TURNS,
    },
    Profile {
        name: "planejador",
        tools: Some(EDIT_TOOLS),
        max_turns: DEFAULT_TURNS,
    },
    Profile {
        name: "arquiteto",
        tools: Some(EDIT_TOOLS),
        max_turns: LONG_TURNS,
    },
    Profile {
        name: "engenheiro",
        tools: Some(EDIT_TOOLS),
        max_turns: DEFAULT_TURNS,
    },
    Profile {
        name: "qa-lead",
        tools: Some(EDIT_TOOLS),
        max_turns: DEFAULT_TURNS,
    },
    Profile {
        name: "test-reviewer",
        tools: Some(EDIT_TOOLS),
        max_turns: DEFAULT_TURNS,
    },
    Profile {
        name: "desenvolvedor",
        tools: Some(EDIT_TOOLS),
        max_turns: LONG_TURNS,
    },
    Profile {
        name: "ui-ux-designer",
        tools: None,
        max_turns: LONG_TURNS,
    },
    Profile {
        name: "qa",
        tools: None,
        max_turns: DEFAULT_TURNS,
    },
];

/// Linhas `maxTurns` e `tools` do front-matter; persona sem perfil herda as ferramentas da sessão (CB-11).
pub fn claude_code_fields(persona: &str) -> String {
    let profile = PROFILES.iter().find(|profile| profile.name == persona);
    let turns = profile.map_or(DEFAULT_TURNS, |profile| profile.max_turns);
    let mut fields = format!("maxTurns: {turns}\n");
    if let Some(tools) = profile.and_then(|profile| profile.tools) {
        fields.push_str(&format!("tools: {tools}\n"));
    }
    fields
}
