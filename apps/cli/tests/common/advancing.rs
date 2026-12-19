//! Tarefas em pasta prontas para finalizar, para o task advance e o task wave advance (SPEC-111).

use super::detail_fixture::{run, set_config, set_status, write_file};
use super::Project;

pub const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
pub const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
pub const SPEC_TEXT: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
pub const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
pub const PASSING: &str = "echo passou";
pub const FAILING: &str = "grep dois a.txt";
pub const TESTS_PROOF: &str = "verificação:testes.txt";

const TESTS_EVIDENCE: &str = "- `testes.txt` (automática, da verificação)\n  - Título: Saída dos testes\n  - Prova: os testes passam.\n  - Trecho: a linha `passou`.\n  - Falha: se aparecer `erro`, os testes quebraram.";

/// Com `echo` vazio, a tarefa só tem a evidência automática da verificação.
pub fn verification(command: &str, echo: &str) -> String {
    let evidences = if echo.is_empty() {
        TESTS_EVIDENCE.to_string()
    } else {
        format!("- `saida.txt` (automática): `echo {echo}`\n  - Título: Saída do eco\n  - Prova: o eco responde.\n  - Trecho: a linha `ok`.\n  - Falha: se aparecer `erro`, o eco quebrou.\n{TESTS_EVIDENCE}")
    };
    format!("### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\n# evidência: testes.txt\n{command}\n```\n\n### Evidências\n\n{evidences}\n")
}

/// Critérios da cena: um por prova, com "Como comprovar" e, se houver, a linha `Prova:`.
pub fn criteria(proofs: &[&str]) -> String {
    let items: Vec<String> = proofs
        .iter()
        .map(|proof| {
            let line = if proof.is_empty() {
                String::new()
            } else {
                format!("\n  > Prova: {proof}")
            };
            format!("- [ ] Critério (RF-01).\n\n  > Como comprovar: ver.{line}")
        })
        .collect();
    format!("### Concluída quando\n\n{}\n", items.join("\n\n"))
}

pub struct Scene<'a> {
    pub command: &'a str,
    pub echo: &'a str,
    pub proofs: &'a [&'a str],
    pub kinds: &'a str,
}

pub const BASE: Scene = Scene {
    command: PASSING,
    echo: "ok",
    proofs: &[TESTS_PROOF],
    kinds: "[]",
};

/// Onda e esperas gravadas no `estado.yml` da tarefa.
pub struct Links<'a> {
    pub wave: Option<u32>,
    pub depends_on: &'a [&'a str],
    pub closes_after: &'a [&'a str],
}

pub const ALONE: Links<'static> = Links {
    wave: None,
    depends_on: &[],
    closes_after: &[],
};

pub fn task_dir(id: &str) -> String {
    format!("vostok/work/tasks/SPEC-001/{id}")
}

/// Arquivo de "Mudar" da tarefa: `TASK-01` muda `a.txt`, `TASK-02` muda `b.txt`.
pub fn change_file(id: &str) -> String {
    let number: u8 = id
        .trim_start_matches("TASK-")
        .parse()
        .expect("ID no formato TASK-NN");
    format!("{}.txt", char::from(b'a' + number - 1))
}

pub fn ok(project: &Project, args: &[&str]) {
    let (success, stdout, stderr) = run(project, args);
    assert!(success, "{args:?}\n{stdout}\n{stderr}");
}

pub fn write_task_folder(project: &Project, id: &str, state: &str, s: &Scene) {
    let parts = [
        ("estado.yml", state.to_string()),
        (
            "execucao.md",
            format!("### Mudar\n\n- `{}` (alterar): muda.\n", change_file(id)),
        ),
        ("verificacao.md", verification(s.command, s.echo)),
        ("criterios.md", criteria(s.proofs)),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ];
    let dir = task_dir(id);
    for (name, text) in parts {
        write_file(project, &format!("{dir}/{name}"), &text);
    }
}

pub fn state_with(id: &str, status: &str, links: &Links) -> String {
    let wave = links
        .wave
        .map(|n| format!("wave: {n}\n"))
        .unwrap_or_default();
    let depends_on = links.depends_on.join(", ");
    let closes_after = links.closes_after.join(", ");
    format!("id: {id}\nspec: SPEC-001\nstatus: {status}\n{wave}depends_on: [{depends_on}]\ncloses_after: [{closes_after}]\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n")
}

pub fn state_of(id: &str, status: &str) -> String {
    state_with(id, status, &ALONE)
}

pub fn project_for(kinds: &str) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", kinds);
    write_file(&project, SPEC_FILE, SPEC_TEXT);
    project
}

/// Tarefa em pasta, com o baseline coletado e o status `executed`.
pub fn add_ready(project: &Project, id: &str, links: &Links, s: &Scene) {
    write_file(project, &change_file(id), "um\n");
    write_task_folder(project, id, &state_with(id, "in_progress", links), s);
    ok(project, &["task", "baseline", "SPEC-001", id]);
    set_status(project, id, "executed");
}

/// TASK-01 em pasta, com o baseline coletado e o status `executed`.
pub fn scene(s: &Scene) -> Project {
    let project = project_for(s.kinds);
    add_ready(&project, "TASK-01", &ALONE, s);
    project
}
