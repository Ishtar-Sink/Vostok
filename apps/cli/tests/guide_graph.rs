//! Consultas dos IDs da spec e do grafo do plano: `vostok spec ids` e `vostok plan graph`
//! (SPEC-113, RF-11 e RF-12), e a recusa do ciclo na decomposição do projeto (CB-12).

mod common;

use std::fs;

use common::{failure_stderr, Project};
use serde_json::{json, Value};

const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const PLAN_FILE: &str = "vostok/work/plans/SPEC-001.md";
const PLAN_STATE: &str = "spec: SPEC-001\nspec_hash: h1\nupdated_at: null\ncontent_hash: h1\n";

fn write(p: &Project, relative: &str, content: &str) {
    let path = p.root().join(relative);
    fs::create_dir_all(path.parent().expect("pasta do arquivo")).expect("criar a pasta");
    fs::write(path, content).expect("gravar o arquivo");
}

fn read(p: &Project, relative: &str) -> String {
    fs::read_to_string(p.root().join(relative)).expect("ler o arquivo")
}

fn spec(p: &Project) {
    write(
        p,
        SPEC_FILE,
        "---\nid: SPEC-001\ntitle: \"Exemplo\"\nstatus: approved\ntype: feature\nupdated_at: null\ncontent_hash: h1\napproved_hash: h1\n---\n\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | Um. |\n| RF-02 | Dois. |\n\n## Requisitos não funcionais\n\n| ID | Requisito | Como verificar |\n|---|---|---|\n| RNF-01 | Rápido. | Medir. |\n\n## Casos de borda\n\n| ID | Situação | Comportamento esperado | Requisitos |\n|---|---|---|---|\n| CB-01 | Vazio. | Avisa. | RF-01 |\n\n## Componentes afetados\n\n| Caminho | Ação | Motivo |\n|---|---|---|\n| `src/a.rs` | criar | Um. |\n| `src/b.rs` | criar | Dois. |\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n| CT-01 | Uso. | Rodar. | Funciona. | RF-01, RF-02 |\n",
    );
}

fn row(id: &str, depends: &str, covers: &str) -> String {
    format!("| {id} | Tarefa {id} | Faz. | tarefa | desenvolvedor | - | {depends} | - | {covers} |")
}

fn plan_with(p: &Project, state: &str, rows: &[String], components: &[(&str, &str)]) {
    let facts: Vec<String> = rows
        .iter()
        .filter_map(|row| row.split('|').nth(1))
        .map(|id| format!("| {} | 0 | 1 | não | não | não |", id.trim()))
        .collect();
    let components: Vec<String> = components
        .iter()
        .map(|(id, path)| format!("| {id} | {path} |"))
        .collect();
    write(
        p,
        PLAN_FILE,
        &format!(
            "---\n{state}---\n\n# Plano\n\n## Visão geral\n\nUm plano.\n\n## Tarefas\n\n| ID | Título | Descrição | Tipo | Persona | Perfil | Dependências | Onda | Cobre |\n|---|---|---|---|---|---|---|---|---|\n{}\n\n## Componentes por tarefa\n\n| ID | Componentes |\n|---|---|\n{}\n\n## Fatos de esforço\n\n| ID | Arquivos a criar | Arquivos a alterar | Contrato público | Inferência | Risco alto |\n|---|---|---|---|---|---|\n{}\n\n## Arquivos em comum por onda\n\n| Onda | Arquivo | Tarefas |\n|---|---|---|\n| - | - | - |\n",
            rows.join("\n"),
            components.join("\n"),
            facts.join("\n")
        ),
    );
}

fn plan(p: &Project, rows: &[String], components: &[(&str, &str)]) {
    plan_with(p, PLAN_STATE, rows, components);
}

fn created_task(p: &Project, id: &str, status: &str, covers: &str) {
    write(
        p,
        &format!("vostok/work/tasks/SPEC-001/{id}.md"),
        &format!("---\nstatus: {status}\ncovers: [{covers}]\n---\n"),
    );
}

fn cycle_plan(p: &Project) {
    let rows = [
        row("TASK-01", "-", "RF-01"),
        row("TASK-02", "TASK-03", "RF-02"),
        row("TASK-03", "TASK-02", "-"),
        row("TASK-04", "TASK-03", "-"),
    ];
    let components = [
        ("TASK-01", "`src/a.rs`"),
        ("TASK-02", "`src/b.rs`"),
        ("TASK-03", "-"),
        ("TASK-04", "-"),
    ];
    plan(p, &rows, &components);
}

fn run(p: &Project, args: &[&str]) -> (i32, String, String) {
    let output = p.vostok().args(args).output().expect("rodar o vostok");
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("saída em UTF-8");
    let code = output.status.code().expect("código de saída");
    (code, text(output.stdout), text(output.stderr))
}

fn passes(p: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(p, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

fn json(p: &Project, args: &[&str]) -> Value {
    let stdout = passes(p, &[args, &["--json"]].concat());
    serde_json::from_str(&stdout).expect("JSON válido")
}

fn tasks_by_id(value: &Value) -> Vec<(String, Value)> {
    value["ids"]
        .as_array()
        .expect("lista de IDs")
        .iter()
        .map(|item| {
            let id = item["id"].as_str().expect("ID em texto").to_string();
            (id, item["tarefas"].clone())
        })
        .collect()
}

fn two_tasks(p: &Project) {
    spec(p);
    let rows = [
        row("TASK-01", "-", "RF-01, CB-01"),
        row("TASK-02", "-", "RF-01"),
    ];
    plan(p, &rows, &[]);
}

#[test]
fn ct12_ids_trazem_secao_obrigatoriedade_e_tarefas() {
    let p = Project::new();
    two_tasks(&p);
    assert_eq!(
        json(&p, &["spec", "ids", "SPEC-001"]),
        json!({
            "ids": [
                {"id": "RF-01", "secao": "Requisitos funcionais", "obrigatorio": true, "tarefas": ["TASK-01", "TASK-02"]},
                {"id": "RF-02", "secao": "Requisitos funcionais", "obrigatorio": true, "tarefas": []},
                {"id": "RNF-01", "secao": "Requisitos não funcionais", "obrigatorio": false, "tarefas": []},
                {"id": "CB-01", "secao": "Casos de borda", "obrigatorio": false, "tarefas": ["TASK-01"]},
                {"id": "CT-01", "secao": "Casos de teste", "obrigatorio": true, "tarefas": []}
            ],
            "parar": null,
            "proximo": "nada a fazer: consulta concluída",
            "codigo": 0
        })
    );
}

#[test]
fn ct12_ids_em_texto() {
    let p = Project::new();
    two_tasks(&p);
    assert_eq!(
        passes(&p, &["spec", "ids", "SPEC-001"]),
        "IDs de SPEC-001:\n\
         - RF-01 (Requisitos funcionais, obrigatório): TASK-01, TASK-02\n\
         - RF-02 (Requisitos funcionais, obrigatório): -\n\
         - RNF-01 (Requisitos não funcionais, não obrigatório): -\n\
         - CB-01 (Casos de borda, não obrigatório): TASK-01\n\
         - CT-01 (Casos de teste, obrigatório): -\n\
         Próximo: nada a fazer: consulta concluída\n"
    );
}

#[test]
fn ct12_ids_somam_as_tarefas_criadas_sem_as_canceladas() {
    let p = Project::new();
    spec(&p);
    plan(&p, &[row("TASK-03", "-", "RF-02")], &[]);
    created_task(&p, "TASK-01", "done", "CT-01");
    created_task(&p, "TASK-02", "cancelled", "RF-01");
    let expected = [
        ("RF-01", json!([])),
        ("RF-02", json!(["TASK-03"])),
        ("RNF-01", json!([])),
        ("CB-01", json!([])),
        ("CT-01", json!(["TASK-01"])),
    ]
    .map(|(id, tasks)| (id.to_string(), tasks));
    assert_eq!(
        tasks_by_id(&json(&p, &["spec", "ids", "SPEC-001"])),
        expected
    );
}

#[test]
fn ct12_ids_sem_plano_saem_sem_tarefas() {
    let p = Project::new();
    spec(&p);
    let ids = tasks_by_id(&json(&p, &["spec", "ids", "SPEC-001"]));
    assert_eq!(ids.len(), 5);
    assert!(ids.iter().all(|(_, tasks)| *tasks == json!([])), "{ids:?}");
}

#[test]
fn ct12_ids_de_spec_inexistente_saem_com_1() {
    let p = Project::new();
    let (code, _, stderr) = run(&p, &["spec", "ids", "SPEC-999"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("spec refinada SPEC-999 não encontrada"),
        "{stderr}"
    );
}

fn stored_wave(p: &Project, id: &str) -> usize {
    let plan = read(p, PLAN_FILE);
    let row = plan
        .lines()
        .find(|line| line.starts_with(&format!("| {id} |")));
    let cell = row.and_then(|row| row.split('|').nth(8));
    let wave = cell.unwrap_or_default().trim().parse();
    wave.unwrap_or_else(|_| panic!("{id} sem onda: {plan}"))
}

#[test]
fn ct13_plano_valido_tem_as_ondas_do_score() {
    let p = Project::new();
    spec(&p);
    let rows = [
        row("TASK-01", "-", "RF-01"),
        row("TASK-02", "TASK-01", "RF-02"),
        row("TASK-03", "-", "CT-01"),
    ];
    let components = [
        ("TASK-01", "`src/a.rs`"),
        ("TASK-02", "`src/b.rs`"),
        ("TASK-03", "`src/a.rs`"),
    ];
    plan(&p, &rows, &components);
    passes(&p, &["plan", "score", "SPEC-001"]);
    let stored = ["TASK-01", "TASK-02", "TASK-03"].map(|id| stored_wave(&p, id));
    assert_eq!(stored, [1, 2, 1]);
    assert_eq!(
        json(&p, &["plan", "graph", "SPEC-001"]),
        json!({
            "tarefas": [
                {"id": "TASK-01", "titulo": "Tarefa TASK-01", "depende_de": [], "fecha_depois_de": [], "onda": stored[0], "cobre": ["RF-01"]},
                {"id": "TASK-02", "titulo": "Tarefa TASK-02", "depende_de": ["TASK-01"], "fecha_depois_de": [], "onda": stored[1], "cobre": ["RF-02"]},
                {"id": "TASK-03", "titulo": "Tarefa TASK-03", "depende_de": [], "fecha_depois_de": [], "onda": stored[2], "cobre": ["CT-01"]}
            ],
            "arquivos_em_comum": [{"onda": 1, "caminho": "src/a.rs", "tarefas": ["TASK-01", "TASK-03"]}],
            "sem_cobertura": [],
            "ciclos": [],
            "parar": null,
            "proximo": "nada a fazer: consulta concluída",
            "codigo": 0
        })
    );
}

#[test]
fn ct13_plano_de_extensao_comeca_na_primeira_onda() {
    let p = Project::new();
    spec(&p);
    created_task(&p, "TASK-01", "done", "RF-01, CT-01");
    let state = format!(
        "{PLAN_STATE}extends: true\nfirst_task: TASK-02\nfirst_wave: 3\ncover_ids: [RF-02]\n"
    );
    plan_with(&p, &state, &[row("TASK-02", "-", "RF-02")], &[]);
    let graph = json(&p, &["plan", "graph", "SPEC-001"]);
    assert_eq!(graph["tarefas"][0]["onda"], json!(3));
    assert_eq!(graph["sem_cobertura"], json!([]));
}

#[test]
fn ct13_id_sem_tarefa_e_listado() {
    let p = Project::new();
    spec(&p);
    plan(&p, &[row("TASK-01", "-", "RF-01")], &[]);
    let graph = json(&p, &["plan", "graph", "SPEC-001"]);
    assert_eq!(graph["sem_cobertura"], json!(["RF-02", "CT-01"]));
    assert_eq!(graph["codigo"], json!(0));
}

#[test]
fn cb12_ciclo_lista_as_tarefas_e_deixa_a_onda_vazia() {
    let p = Project::new();
    spec(&p);
    cycle_plan(&p);
    let graph = json(&p, &["plan", "graph", "SPEC-001"]);
    let waves: Vec<&Value> = (0..4).map(|n| &graph["tarefas"][n]["onda"]).collect();
    assert_eq!(waves, [&json!(1), &Value::Null, &Value::Null, &Value::Null]);
    assert_eq!(graph["ciclos"], json!([["TASK-02", "TASK-03"]]));
}

#[test]
fn ct13_grafo_em_texto() {
    let p = Project::new();
    spec(&p);
    cycle_plan(&p);
    assert_eq!(
        passes(&p, &["plan", "graph", "SPEC-001"]),
        "Grafo do plano de SPEC-001:\n\
         - TASK-01 (onda 1): Tarefa TASK-01; depende de -; fecha depois de -; cobre RF-01\n\
         - TASK-02 (onda -): Tarefa TASK-02; depende de TASK-03; fecha depois de -; cobre RF-02\n\
         - TASK-03 (onda -): Tarefa TASK-03; depende de TASK-02; fecha depois de -; cobre -\n\
         - TASK-04 (onda -): Tarefa TASK-04; depende de TASK-03; fecha depois de -; cobre -\n\
         Arquivos em comum por onda:\n\
         - nenhum\n\
         Sem tarefa: CT-01\n\
         Ciclos:\n\
         - TASK-02, TASK-03\n\
         Próximo: nada a fazer: consulta concluída\n"
    );
}

#[test]
fn ct13_grafo_sem_plano_sai_com_1() {
    let p = Project::new();
    spec(&p);
    let (code, _, stderr) = run(&p, &["plan", "graph", "SPEC-001"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("a spec SPEC-001 não tem plano de tarefas"),
        "{stderr}"
    );
}

#[test]
fn ct13_ids_e_grafo_nao_gravam_nada() {
    let p = Project::new();
    two_tasks(&p);
    let before = [read(&p, SPEC_FILE), read(&p, PLAN_FILE)];
    passes(&p, &["spec", "ids", "SPEC-001"]);
    passes(&p, &["plan", "graph", "SPEC-001"]);
    assert_eq!([read(&p, SPEC_FILE), read(&p, PLAN_FILE)], before);
}

fn edit_project_file(p: &Project, file: &str, from: &str, to: &str) {
    let relative = format!("vostok/work/projects/PRJ-001/{file}");
    let content = read(p, &relative);
    assert!(content.contains(from), "trecho ausente em {file}: {from}");
    write(p, &relative, &content.replacen(from, to, 1));
}

fn proposed_row(id: &str, covers: &str, depends: &str) -> String {
    format!("| {id} | Spec {id} | feature | objetivo de {id} | fronteira de {id} | {covers} | {depends} | 1 | - |")
}

#[test]
fn cb12_ciclo_no_projeto_recusa_sem_gravar() {
    let p = Project::new();
    passes(&p, &["project", "new", "Loja"]);
    let requirements = "| RP-01 | Requisito RP-01 |\n| RP-02 | Requisito RP-02 |";
    edit_project_file(&p, "projeto.md", "| - | - |", requirements);
    let rows = [
        proposed_row("P-01", "RP-01", "P-02"),
        proposed_row("P-02", "RP-02", "P-01"),
    ];
    edit_project_file(
        &p,
        "decomposicao.md",
        "| - | - | - | - | - | - | - | - | - |",
        &rows.join("\n"),
    );
    let files = ["decomposicao.md", "estado.yml"];
    let state = || files.map(|file| read(&p, &format!("vostok/work/projects/PRJ-001/{file}")));
    let before = state();
    let stderr = failure_stderr(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    assert!(
        stderr.contains("dependência circular entre as specs propostas: P-01, P-02"),
        "{stderr}"
    );
    assert_eq!(state(), before);
}
