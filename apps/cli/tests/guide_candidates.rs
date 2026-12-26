//! Alvos por skill: `vostok spec candidates` e `vostok project candidates` (SPEC-113, RF-05).

mod common;

use std::fs;
use std::path::Path;

use common::Project;

const SPEC_SKILLS: [&str; 7] = [
    "refine-spec",
    "adjust-spec",
    "approve-spec",
    "plan-tasks",
    "adjust-plan",
    "approve-plan",
    "finalize-spec",
];
const PROJECT_SKILLS: [&str; 4] = [
    "decompose-project",
    "adjust-project",
    "approve-project",
    "refine-project",
];

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().expect("pasta do arquivo")).expect("criar a pasta");
    fs::write(path, content).expect("gravar o arquivo");
}

fn draft_with(project: &Project, id: &str, status: &str, extra: &str) {
    write(
        &project
            .harness()
            .join(format!("work/specs/draft/{id}-exemplo.md")),
        &format!("---\nid: {id}\ntitle: \"Rascunho {id}\"\nstatus: {status}\n{extra}---\n\n# X\n"),
    );
}

fn draft(project: &Project, id: &str, status: &str) {
    draft_with(project, id, status, "");
}

fn refined(project: &Project, id: &str, status: &str) {
    write(
        &project
            .harness()
            .join(format!("work/specs/refined/{id}-exemplo.md")),
        &format!(
            "---\nid: {id}\ntitle: \"Refinada {id}\"\nstatus: {status}\napproved_hash: h1\n---\n\n# X\n"
        ),
    );
}

fn plan(project: &Project, id: &str) {
    write(
        &project.harness().join(format!("work/plans/{id}.md")),
        &format!("---\nspec: {id}\nspec_hash: h1\n---\n"),
    );
}

fn prj(project: &Project, id: &str, status: &str) {
    write(
        &project
            .harness()
            .join(format!("work/projects/{id}/estado.yml")),
        &format!("id: {id}\ntitle: \"Projeto {id}\"\nstatus: {status}\n"),
    );
}

fn child(project: &Project, spec_id: &str, project_id: &str) {
    draft_with(
        project,
        spec_id,
        "draft",
        &format!("parent: {project_id}\n"),
    );
}

fn run(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().expect("rodar vostok");
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("saída em UTF-8");
    (
        output.status.code().expect("código de saída"),
        text(output.stdout),
        text(output.stderr),
    )
}

fn level_of(skill: &str) -> &'static str {
    if SPEC_SKILLS.contains(&skill) {
        "spec"
    } else {
        "project"
    }
}

fn all_skills() -> impl Iterator<Item = &'static str> {
    SPEC_SKILLS.into_iter().chain(PROJECT_SKILLS)
}

/// Cria um item, com o número `number`, em que `skill` pode atuar, e devolve o ID e o status dele.
fn target(project: &Project, skill: &str, number: u32) -> (String, &'static str) {
    let spec = format!("SPEC-{number:03}");
    let prj_id = format!("PRJ-{number:03}");
    let spec_status = |status: &'static str| {
        refined(project, &spec, status);
        (spec.clone(), status)
    };
    let project_status = |status: &'static str| {
        prj(project, &prj_id, status);
        (prj_id.clone(), status)
    };
    match skill {
        "refine-spec" => {
            draft(project, &spec, "draft");
            (spec, "draft")
        }
        "adjust-spec" | "approve-spec" => spec_status("refined"),
        "plan-tasks" => spec_status("approved"),
        "adjust-plan" | "approve-plan" => {
            plan(project, &spec);
            spec_status("approved")
        }
        "finalize-spec" => spec_status("implemented"),
        "decompose-project" => project_status("draft"),
        "adjust-project" | "approve-project" => project_status("proposed"),
        "refine-project" => {
            child(project, &spec, &prj_id);
            project_status("approved")
        }
        other => panic!("skill sem exemplo: {other}"),
    }
}

#[test]
fn candidates_sem_alvo_sai_com_4_em_cada_skill() {
    let project = Project::new();
    for skill in all_skills() {
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill]);
        assert_eq!(code, 4, "{skill}: {out}");
        assert!(
            out.contains(&format!("Parar: nenhum item serve para {skill}\n")),
            "{skill}: {out}"
        );
    }
}

#[test]
fn candidates_um_alvo_sai_com_0_em_cada_skill() {
    for skill in all_skills() {
        let project = Project::new();
        let (id, status) = target(&project, skill, 1);
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill]);
        assert_eq!(code, 0, "{skill}: {out}");
        assert!(
            out.contains(&format!("\n- {id} ({status}): ")),
            "{skill}: {out}"
        );
        assert!(
            out.contains(&format!("Próximo: seguir a skill {skill} com {id}\n")),
            "{skill}: {out}"
        );
        assert!(!out.contains("Parar:"), "{skill}: {out}");
    }
}

#[test]
fn candidates_varios_alvos_saem_com_4_em_cada_skill() {
    for skill in all_skills() {
        let project = Project::new();
        let (first, status) = target(&project, skill, 1);
        let (second, _) = target(&project, skill, 2);
        if skill == "plan-tasks" {
            refined(&project, "SPEC-003", "approved");
            plan(&project, "SPEC-003");
        }
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill]);
        assert_eq!(code, 4, "{skill}: {out}");
        for id in [first, second] {
            assert!(
                out.contains(&format!("\n- {id} ({status}): ")),
                "{skill}: {out}"
            );
        }
        assert!(
            out.contains(&format!("Parar: 2 itens servem para {skill}\n")),
            "{skill}: {out}"
        );
        assert!(!out.contains("SPEC-003"), "{skill}: {out}");
    }
}

#[test]
fn candidates_rascunho_e_refinada_contam_uma_vez() {
    let project = Project::new();
    draft(&project, "SPEC-001", "refined");
    refined(&project, "SPEC-001", "refined");
    let (code, out, _) = run(&project, &["spec", "candidates", "approve-spec"]);
    let items: Vec<&str> = out.lines().filter(|line| line.starts_with("- ")).collect();
    assert_eq!(
        items,
        ["- SPEC-001 (refined): Refinada SPEC-001"],
        "código {code}"
    );
    assert_eq!(code, 0);
    assert_eq!(run(&project, &["spec", "candidates", "refine-spec"]).0, 4);

    draft(&project, "SPEC-001", "draft");
    assert_eq!(run(&project, &["spec", "candidates", "refine-spec"]).0, 0);
    assert_eq!(run(&project, &["spec", "candidates", "approve-spec"]).0, 4);
}

#[test]
fn candidates_item_citado_que_serve_sai_com_0() {
    let project = Project::new();
    refined(&project, "SPEC-001", "refined");
    refined(&project, "SPEC-002", "planned");
    prj(&project, "PRJ-001", "approved");
    prj(&project, "PRJ-002", "clear");
    for (skill, id) in [
        ("approve-spec", "SPEC-001"),
        ("plan-tasks", "SPEC-002"),
        ("adjust-project", "PRJ-001"),
        ("adjust-project", "PRJ-002"),
    ] {
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill, id]);
        assert_eq!(code, 0, "{skill} {id}: {out}");
        assert!(
            out.contains(&format!("Próximo: seguir a skill {skill} com {id}\n")),
            "{skill} {id}: {out}"
        );
    }
    for skill in ["plan-tasks", "adjust-project"] {
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill]);
        assert_eq!(code, 4, "sem citação, {skill} não os lista: {out}");
    }
}

#[test]
fn candidates_item_citado_recusado_diz_status_e_skill_certa() {
    let project = Project::new();
    refined(&project, "SPEC-001", "approved");
    write(
        &project.harness().join("work/.archive/SPEC-002/spec.md"),
        "---\nid: SPEC-002\ntitle: \"Arquivada\"\nstatus: archived\n---\n\n# X\n",
    );
    prj(&project, "PRJ-001", "draft");
    let ended = "Próximo: nada a fazer: informar o usuário e encerrar a skill\n";
    for (skill, id, status, next) in [
        (
            "approve-spec",
            "SPEC-001",
            "approved",
            "Próximo: usar a skill plan-tasks com SPEC-001\n",
        ),
        ("adjust-spec", "SPEC-002", "archived", ended),
        (
            "approve-project",
            "PRJ-001",
            "draft",
            "Próximo: usar a skill decompose-project com PRJ-001\n",
        ),
    ] {
        let (code, out, _) = run(&project, &[level_of(skill), "candidates", skill, id]);
        assert_eq!(code, 4, "{skill} {id}: {out}");
        assert!(
            out.contains(&format!("status '{status}'")),
            "{skill} {id}: {out}"
        );
        assert!(out.contains(next), "{skill} {id}: {out}");
    }
}

#[test]
fn candidates_skill_desconhecida_lista_as_aceitas() {
    let project = Project::new();
    let (code, _, err) = run(&project, &["spec", "candidates", "foo"]);
    assert_eq!(code, 1);
    assert!(err.contains("skill desconhecida: 'foo'"), "{err}");
    assert!(err.contains(&SPEC_SKILLS.join(", ")), "{err}");

    let (code, _, err) = run(&project, &["project", "candidates", "approve-spec"]);
    assert_eq!(code, 1);
    assert!(err.contains("skill desconhecida: 'approve-spec'"), "{err}");
    assert!(err.contains(&PROJECT_SKILLS.join(", ")), "{err}");
}

#[test]
fn candidates_item_inexistente_sai_com_1() {
    let project = Project::new();
    let (code, _, err) = run(
        &project,
        &["spec", "candidates", "approve-spec", "SPEC-999"],
    );
    assert_eq!(code, 1);
    assert!(err.contains("spec SPEC-999 não encontrada"), "{err}");

    let (code, _, err) = run(
        &project,
        &["project", "candidates", "approve-project", "abc"],
    );
    assert_eq!(code, 1);
    assert!(err.contains("ID de projeto inválido: 'abc'"), "{err}");
}

#[test]
fn candidates_json_tem_as_chaves_e_o_codigo() {
    let project = Project::new();
    refined(&project, "SPEC-001", "refined");
    let json = |project: &Project| {
        let (code, out, _) = run(project, &["spec", "candidates", "approve-spec", "--json"]);
        let value: serde_json::Value = serde_json::from_str(&out).expect("JSON válido");
        (code, value)
    };
    let (code, value) = json(&project);
    assert_eq!(code, 0);
    assert_eq!(value["codigo"], 0);
    assert!(value.as_object().expect("objeto").contains_key("parar"));
    assert!(value["parar"].is_null());

    refined(&project, "SPEC-002", "refined");
    let (code, value) = json(&project);
    assert_eq!(code, 4);
    assert_eq!(
        value,
        serde_json::json!({
            "skill": "approve-spec",
            "candidatos": [
                {"id": "SPEC-001", "titulo": "Refinada SPEC-001", "status": "refined"},
                {"id": "SPEC-002", "titulo": "Refinada SPEC-002", "status": "refined"},
            ],
            "parar": "2 itens servem para approve-spec",
            "proximo": "perguntar ao usuário qual usar e seguir a skill approve-spec",
            "codigo": 4,
        })
    );
}
