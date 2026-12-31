//! Projeto de teste do detalhamento por dependências (SPEC-109): plano de 6 tarefas em 3 ondas e
//! plano de extensão, com os helpers de `tests/plan.rs`.

use super::approval::approve_shown;
use super::{task_format, Project};

pub const FACTS_HEADER: &str = "| ID | Arquivos a criar | Arquivos a alterar | Contrato público | Inferência | Risco alto |\n|---|---|---|---|---|---|";

pub const DETAIL_SPEC: &str = "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Um. |\n| RF-02 | Dois. |\n| RF-03 | Três. |\n| RF-04 | Quatro. |\n| RF-05 | Cinco. |\n| RF-06 | Seis. |\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n| CT-01 | Caso. | Rodar. | Ok. | RF-01 |\n";

pub const SHORT_SPEC: &str = "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Um. |\n| RF-02 | Dois. |\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n| CT-01 | Caso. | Rodar. | Ok. | RF-01 |\n";

/// Bloco da "Verificação" das tarefas de `detailed_evidences`.
const ECHO_VERIFY: &str = "```bash\necho passou\n```";

pub fn write_file(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

pub fn spec_and_plan(project: &Project, kind: &str, spec_body: &str, plan_body: &str) {
    use vostok::support::sha256_hex;
    let spec_hash = sha256_hex(spec_body.as_bytes());
    write_file(
        project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        &format!("---\nid: SPEC-001\ntitle: \"Exemplo\"\nstatus: approved\ntype: {kind}\nupdated_at: null\ncontent_hash: {spec_hash}\napproved_hash: {spec_hash}\n---\n{spec_body}"),
    );
    let plan_hash = sha256_hex(plan_body.as_bytes());
    write_file(
        project,
        "vostok/work/plans/SPEC-001.md",
        &format!("---\nspec: SPEC-001\nspec_hash: {spec_hash}\ncontent_hash: {plan_hash}\n---\n{plan_body}"),
    );
}

pub fn profile_plan(rows: &str, facts: &str) -> String {
    format!("\n# Plano\n\n## Visão geral\n\nUm plano.\n\n## Tarefas\n\n| ID | Título | Descrição | Tipo | Persona | Perfil | Dependências | Cobre |\n|---|---|---|---|---|---|---|---|\n{rows}\n\n## Fatos de esforço\n\n{FACTS_HEADER}\n{facts}\n")
}

pub fn score(project: &Project) -> String {
    let output = project
        .vostok()
        .args(["plan", "score", "SPEC-001"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn task_row(id: &str, depends: &str, covers: &str) -> String {
    format!("| {id} | Tarefa {id} | Faz. | tarefa | desenvolvedor | - | {depends} | {covers} |")
}

fn facts(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| format!("| {id} | 0 | 2 | sim | não | não |"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Linhas do plano de 6 tarefas em 3 ondas: TASK-01 e TASK-02 sem dependência.
pub fn six_task_rows() -> String {
    [
        task_row("TASK-01", "-", "RF-01, CT-01"),
        task_row("TASK-02", "-", "RF-02"),
        task_row("TASK-03", "TASK-01", "RF-03"),
        task_row("TASK-04", "TASK-02", "RF-04"),
        task_row("TASK-05", "TASK-03", "RF-05"),
        task_row("TASK-06", "TASK-04", "RF-06"),
    ]
    .join("\n")
}

pub const SIX_IDS: [&str; 6] = [
    "TASK-01", "TASK-02", "TASK-03", "TASK-04", "TASK-05", "TASK-06",
];

/// Spec aprovada com o plano de 6 tarefas pontuado e as tarefas criadas, sem detalhe.
pub fn six_task_project() -> Project {
    let project = Project::new();
    spec_and_plan(
        &project,
        "improvement",
        DETAIL_SPEC,
        &profile_plan(&six_task_rows(), &facts(&SIX_IDS)),
    );
    set_config(&project, "story_threshold", "0");
    score(&project);
    create_tasks(&project);
    project
}

/// Spec aprovada com um plano pontuado de duas tarefas sem dependência, ainda por criar.
pub fn two_roots_plan() -> Project {
    let project = Project::new();
    let rows = [
        task_row("TASK-01", "-", "RF-01, CT-01"),
        task_row("TASK-02", "-", "RF-02"),
    ]
    .join("\n");
    spec_and_plan(
        &project,
        "improvement",
        SHORT_SPEC,
        &profile_plan(&rows, &facts(&["TASK-01", "TASK-02"])),
    );
    score(&project);
    project
}

/// Plano de duas tarefas sem dependência, criadas e sem detalhe.
pub fn two_roots_project() -> Project {
    let project = two_roots_plan();
    create_tasks(&project);
    project
}

/// Cria as tarefas no formato 1, o dos testes anteriores ao resumo.
pub fn create_tasks(project: &Project) {
    task_format::legacy_templates(project);
    create_current_tasks(project);
}

/// Cria as tarefas no formato dos templates do pacote.
pub fn create_current_tasks(project: &Project) {
    approve_shown(
        project,
        &["plan", "validate", "SPEC-001"],
        &["plan", "approve", "create-tasks", "SPEC-001"],
    )
    .success();
}

pub fn extension_plan(project: &Project, rows: &str, facts: &str, components: &str) {
    use vostok::support::sha256_hex;
    project
        .vostok()
        .args(["plan", "extend", "SPEC-001"])
        .assert()
        .success();
    let path = project.root().join("vostok/work/plans/SPEC-001.md");
    let content = std::fs::read_to_string(&path)
        .unwrap()
        .replace("#{PLAN_OVERVIEW}", "Tarefas novas.")
        .replace("#{PLAN_TASKS}", rows)
        .replace("#{PLAN_COMPONENTS}", components)
        .replace("#{PLAN_FACTS}", facts);
    let (front, body) = content[4..].split_once("\n---\n").unwrap();
    let hash = sha256_hex(body.as_bytes());
    let front: String = front
        .lines()
        .map(|line| {
            if line.starts_with("content_hash:") {
                format!("content_hash: {hash}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&path, format!("---\n{front}\n---\n{body}")).unwrap();
}

pub fn extension_row(id: &str, depends: &str, covers: &str) -> String {
    format!(
        "| {id} | Tarefa {id} | Faz. | tarefa | desenvolvedor | - | {depends} | - | - | {covers} |"
    )
}

pub fn extension_facts(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| format!("| {id} | - | - | não | não | não |"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn extension_components(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| format!("| {id} | - |"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Spec com `status` e tarefas `(id, status, covers, wave)` só com o `estado.yml`.
pub fn spec_with_status(
    project: &Project,
    status: &str,
    spec_body: &str,
    tasks: &[(&str, &str, &str, &str)],
) {
    use vostok::support::sha256_hex;
    let hash = sha256_hex(spec_body.as_bytes());
    write_file(
        project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        &format!("---\nid: SPEC-001\ntitle: \"Exemplo\"\nstatus: {status}\ntype: improvement\nupdated_at: null\ncontent_hash: {hash}\napproved_hash: {hash}\n---\n{spec_body}"),
    );
    for (id, task_status, covers, wave) in tasks {
        write_file(
            project,
            &format!("vostok/work/tasks/SPEC-001/{id}/estado.yml"),
            &format!("id: {id}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: []\nwave: {wave}\ncovers: [{covers}]\nstatus: {task_status}\n"),
        );
    }
}

/// Preenche as variáveis `#{...}` dos arquivos da tarefa com um detalhe mínimo e válido.
pub fn fill_task(project: &Project, id: &str, covers: &str) {
    let dir = project
        .root()
        .join(format!("vostok/work/tasks/SPEC-001/{id}"));
    let values = [
        ("TASK_READ", "- `README.md`".to_string()),
        (
            "TASK_CHANGE",
            "- `novo.txt` (criar): arquivo novo.".to_string(),
        ),
        (
            "TASK_DECISIONS",
            "| Decisão | Motivo |\n|---|---|\n| Um arquivo | Basta |".to_string(),
        ),
        ("TASK_STEPS", "1. Crie o arquivo.".to_string()),
        ("TASK_BASELINE", "- `true`".to_string()),
        ("TASK_VERIFY", "```bash\ntrue\n```".to_string()),
        ("TASK_EVIDENCE", "Não se aplica.".to_string()),
        (
            "TASK_DONE",
            format!("- [ ] Pronto ({covers}).\n\n  > Como comprovar: ver o arquivo `novo.txt`."),
        ),
        ("TASK_EXECUTIVE", "Resumo.".to_string()),
        ("TASK_TECHNICAL", "Detalhes.".to_string()),
        (
            "TASK_SUMMARY",
            "o arquivo novo passa a existir.".to_string(),
        ),
    ];
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("md") {
            continue;
        }
        let mut text = std::fs::read_to_string(&path).unwrap();
        for (name, value) in &values {
            text = text.replace(&format!("#{{{name}}}"), value);
        }
        std::fs::write(&path, text).unwrap();
    }
}

/// Troca em `vostok/config/tasks.yml` a linha de `key`; sem a linha, acrescenta no fim.
pub fn set_config(project: &Project, key: &str, value: &str) {
    let path = project.harness().join("config/tasks.yml");
    let text = std::fs::read_to_string(&path).unwrap();
    let prefix = format!("{key}:");
    let line = format!("{key}: {value}");
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|current| {
            if current.starts_with(&prefix) {
                found = true;
                line.clone()
            } else {
                current.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
}

/// Troca a linha `{key}:` do `estado.yml` da tarefa.
pub fn set_state(project: &Project, id: &str, key: &str, value: &str) {
    let path = project
        .root()
        .join(format!("vostok/work/tasks/SPEC-001/{id}/estado.yml"));
    let text = std::fs::read_to_string(&path).unwrap();
    let prefix = format!("{key}:");
    let changed: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with(&prefix) {
                format!("{key}: {value}")
            } else {
                line.to_string()
            }
        })
        .collect();
    std::fs::write(&path, changed.join("\n") + "\n").unwrap();
}

/// Troca a linha `status:` do `estado.yml` da tarefa.
pub fn set_status(project: &Project, id: &str, status: &str) {
    set_state(project, id, "status", status);
}

/// Plano de 6 tarefas com a TASK-01 e a TASK-02 detalhadas e o plano marcado como planejado.
pub fn planned_six_tasks() -> Project {
    let project = six_task_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    let (ok, _, stderr) = run(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    assert!(ok, "{stderr}");
    project
}

/// Sucesso, stdout e stderr do comando `vostok` com `args`.
pub fn run(project: &Project, args: &[&str]) -> (bool, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// Conteúdo de `vostok/work/tasks/SPEC-001/{id}/{name}`, vazio se não existir.
pub fn task_file(project: &Project, id: &str, name: &str) -> String {
    std::fs::read_to_string(
        project
            .root()
            .join(format!("vostok/work/tasks/SPEC-001/{id}/{name}")),
    )
    .unwrap_or_default()
}

/// Plano de duas tarefas com a TASK-01 detalhada e `evidences` em "Evidências".
pub fn detailed_evidences(evidences: &str) -> Project {
    let p = two_roots_project();
    fill_task(&p, "TASK-01", "RF-01, CT-01");
    fill_task(&p, "TASK-02", "RF-02");
    write_file(
        &p,
        "vostok/work/tasks/SPEC-001/TASK-01/verificacao.md",
        &format!(
            "### Baseline\n\n- `true`\n\n### Verificação\n\n{ECHO_VERIFY}\n\n### Evidências\n\n{evidences}\n"
        ),
    );
    p
}

/// Sucesso e stderr do `plan approve validate` e do `task adjust validate`.
pub fn validators(project: &Project) -> [(bool, String); 2] {
    [
        vec!["plan", "approve", "validate", "SPEC-001"],
        vec!["task", "adjust", "validate", "SPEC-001", "TASK-01"],
    ]
    .map(|args| {
        let (ok, _, stderr) = run(project, &args);
        (ok, stderr)
    })
}
