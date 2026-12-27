//! Montagem de tarefas em cada formato: executivo e técnico no antigo, resumo no novo (SPEC-130).

use std::path::Path;

use super::Project;

const TEMPLATES: &str = "vostok/templates/task";
const DECISIONS_TITLE: &str = "### Decisões";
const STEPS_TITLE: &str = "### Passos";

pub const DECISIONS_BLOCK: &str =
    "### Decisões\n\n| Decisão | Motivo |\n|---|---|\n| Um arquivo | Basta |\n\n";

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn without_flow(state: &str) -> String {
    state
        .lines()
        .filter(|line| !line.starts_with("flow:"))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn without_decisions(execution: &str) -> String {
    let mut inside = false;
    execution
        .lines()
        .filter(|line| {
            inside = *line == DECISIONS_TITLE || (inside && *line != STEPS_TITLE);
            !inside
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

fn with_decisions(execution: &str) -> String {
    if execution.lines().any(|line| line == DECISIONS_TITLE) {
        return execution.to_string();
    }
    match execution.find(STEPS_TITLE) {
        Some(at) => format!("{}{DECISIONS_BLOCK}{}", &execution[..at], &execution[at..]),
        None => format!("{}\n\n{DECISIONS_BLOCK}", execution.trim_end()),
    }
}

fn write_if_missing(path: &Path, text: &str) {
    if !path.is_file() {
        std::fs::write(path, text).unwrap();
    }
}

/// Deixa os templates do projeto como antes do formato novo: a tarefa criada nasce no formato 1.
pub fn legacy_templates(project: &Project) {
    let dir = project.root().join(TEMPLATES);
    let state = dir.join("estado.yml");
    std::fs::write(&state, without_flow(&read(&state))).unwrap();
    let execution = dir.join("execucao.md");
    std::fs::write(&execution, without_decisions(&read(&execution))).unwrap();
}

/// Converte uma tarefa já criada, trocando juntos a marca e os arquivos. `folder` é relativo a
/// `vostok/work/tasks/`. Chame antes de registrar ou aprovar, porque o `estado.yml` muda.
pub fn set_format(project: &Project, folder: &str, lean: bool) {
    let dir = project.root().join("vostok/work/tasks").join(folder);
    let state = dir.join("estado.yml");
    let kept = without_flow(&read(&state));
    if !lean {
        std::fs::write(&state, kept).unwrap();
        let _ = std::fs::remove_file(dir.join("resumo.md"));
        write_if_missing(&dir.join("executivo.md"), "Resumo.\n");
        write_if_missing(&dir.join("tecnico.md"), "Detalhes.\n");
        return;
    }
    std::fs::write(&state, format!("{kept}flow: 2\n")).unwrap();
    for name in ["executivo.md", "tecnico.md"] {
        let _ = std::fs::remove_file(dir.join(name));
    }
    write_if_missing(
        &dir.join("resumo.md"),
        "**Vai mudar:** o arquivo novo passa a existir.\n",
    );
    let execution = dir.join("execucao.md");
    std::fs::write(&execution, with_decisions(&read(&execution))).unwrap();
}
