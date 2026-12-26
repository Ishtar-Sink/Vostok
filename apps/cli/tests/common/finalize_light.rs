//! Projetos dos testes de finalização: o modo completo e as tarefas da finalização leve (SPEC-108).

use super::detail_fixture::write_file;
use super::Project;

const LIMIT_KEY: &str = "finalize_light_max_tasks:";
const SPECS_CONFIG: &str = "vostok/config/specs.yml";
const SPEC: &str = "---\nid: SPEC-001\ntitle: Exemplo\nstatus: implemented\n---\n\n# Exemplo\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Um. |\n| RF-02 | Dois. |\n\n## Critérios de aceite\n\n- [ ] CA-01: Um (RF-01).\n- [ ] CA-02: Fora (RF-09).\n";
const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-10-14 | conclusão | done | ok |\n";

pub fn read(project: &Project, relative: &str) -> String {
    let path = project.root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Tira de `specs.yml` o limite da finalização leve, como num harness anterior a ele.
pub fn drop_light_limit(project: &Project) {
    let kept: Vec<String> = read(project, SPECS_CONFIG)
        .lines()
        .filter(|line| !line.starts_with(LIMIT_KEY))
        .map(str::to_string)
        .collect();
    write_file(project, SPECS_CONFIG, &(kept.join("\n") + "\n"));
}

pub fn set_light_limit(project: &Project, value: &str) {
    drop_light_limit(project);
    let text = read(project, SPECS_CONFIG);
    write_file(
        project,
        SPECS_CONFIG,
        &format!("{text}{LIMIT_KEY} {value}\n"),
    );
}

/// Projeto com a finalização leve desligada: a finalização com síntese.
pub fn full_project() -> Project {
    let project = Project::new();
    set_light_limit(&project, "0");
    project
}

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
pub fn run(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

#[track_caller]
pub fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

pub fn write_spec(project: &Project) {
    write_file(
        project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        SPEC,
    );
}

pub fn write_task(project: &Project, folder: &str, id: &str, status: &str, covers: &str) {
    let parts = [
        ("estado.yml", format!("id: {id}\ntitle: \"Tarefa {id}\"\nstatus: {status}\ncovers: [{covers}]\n")),
        ("execucao.md", format!("### Mudar\n\n- `src/{id}.rs` (criar): novo.\n")),
        ("verificacao.md", format!("### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática, da verificação)\n  - Título: Saída da {id}\n")),
        ("criterios.md", "### Concluída quando\n\n- [x] Feito.\n".to_string()),
        ("executivo.md", format!("Resumo da {id}.\n")),
        ("tecnico.md", format!("Técnico da {id}.\n")),
        ("registro.md", RECORD.to_string()),
        ("evidencias/saida.txt", format!("$ echo {id}\n{id}\n")),
    ];
    for (name, text) in parts {
        write_file(
            project,
            &format!("vostok/work/tasks/{folder}/{name}"),
            &text,
        );
    }
}

/// SPEC-001 implementada, com uma tarefa por status.
pub fn spec_with(statuses: &[&str]) -> Project {
    let project = Project::new();
    write_spec(&project);
    for (index, status) in statuses.iter().enumerate() {
        let number = index + 1;
        let id = format!("TASK-0{number}");
        write_task(
            &project,
            &format!("SPEC-001/{id}"),
            &id,
            status,
            &format!("RF-0{number}"),
        );
    }
    project
}

fn value_of<'a>(name: &str, delivered: &'a str) -> &'a str {
    match name {
        "EXEC_DELIVERED" => delivered,
        "EXEC_VALUE_INDICATOR" | "TECH_NUMBERS" => "Não se aplica.",
        "EXEC_NUMBERS" => "- **2** tarefas concluídas",
        "TECH_OPERATION" => "1. Rodar `vostok finalize build`.",
        "TECH_CODE_MAP" => {
            "| Caminho | Papel | Testes |\n|---|---|---|\n| `src/novo.rs` | novo | `novo_` |"
        }
        "EVIDENCE_COVERAGE" => {
            "| ID | O que foi verificado | Evidência |\n|---|---|---|\n| RF-01, RF-02 | saída | TASK-01 / saida.txt |\n| CA-01 | atendido: um | TASK-01 / saida.txt |\n| CA-02 | atendido: dois | TASK-01 / saida.txt |"
        }
        _ => "Texto.",
    }
}

/// Troca cada variável `#{NOME}` pelo valor dela, sem mexer no comentário do modelo ao redor.
pub fn fill_content(content: &str, delivered: &str) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some((before, tail)) = rest.split_once("#{") {
        let (name, after) = tail.split_once('}').expect("variável sem fechamento");
        out.push_str(before);
        out.push_str(value_of(name, delivered));
        rest = after;
    }
    out.push_str(rest);
    out
}
