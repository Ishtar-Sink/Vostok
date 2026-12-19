//! Fixture de tarefas em execução para o fechamento da onda e a recusa do --antecipada (SPEC-111).

use assert_cmd::Command;

use super::detail_fixture::{run, set_config, task_file, write_file};
use super::Project;

pub const SPEC: &str = "SPEC-001";
pub const PASSING: &str = "```bash\ntrue\n```";
pub const FAILING: &str = "```bash\nfalse\n```";
pub const NO_BLOCK: &str = "Não se aplica.";

pub fn project(review_kinds: &str) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", review_kinds);
    write_file(&project, "valor.txt", "a\n");
    project
}

pub fn add(project: &Project, id: &str, verify: &str) {
    let folder = format!("vostok/work/tasks/{SPEC}/{id}");
    let state = format!("id: {id}\nspec: {SPEC}\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: []\ncloses_after: []\ncovers: [RF-01]\ntype: tarefa\nlabels: [{SPEC}, simples]\nstatus: pending\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n");
    let verification = format!("### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n{verify}\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n");
    let record = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
    let files = [
        ("estado.yml", state.as_str()),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n"),
        ("verificacao.md", verification.as_str()),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n"),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhes.\n"),
        ("registro.md", record),
    ];
    for (name, content) in files {
        write_file(project, &format!("{folder}/{name}"), content);
    }
}

fn succeed(project: &Project, args: &[&str]) {
    let (ok, stdout, stderr) = run(project, args);
    assert!(ok, "{args:?}: {stdout}{stderr}");
}

pub fn approve(project: &Project, id: &str) {
    succeed(project, &["task", "adjust", "record-manual", SPEC, id]);
    succeed(project, &["task", "approve", "approve", SPEC, id]);
}

pub fn start(project: &Project, id: &str) {
    approve(project, id);
    succeed(project, &["task", "start", SPEC, id]);
}

pub fn state(project: &Project, id: &str) -> String {
    task_file(project, id, "estado.yml")
}

pub fn record(project: &Project, id: &str) -> String {
    task_file(project, id, "registro.md")
}

/// Roda o `task check` (que precisa passar) e devolve o `task evidence --antecipada` sem executá-lo.
pub fn checked_ahead(project: &Project, spec: &str, task: &str) -> Command {
    project
        .vostok()
        .args(["task", "check", spec, task])
        .assert()
        .success();
    let mut command = project.vostok();
    command.args(["task", "evidence", spec, task, "--antecipada"]);
    command
}
