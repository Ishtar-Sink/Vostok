//! Próximo passo do plano: `vostok plan next` (SPEC-113, RF-02, RF-04).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{passes, run};
use common::next_steps::Subject;
use common::plan_fixture::{
    created, detailed, edit_plan, edit_spec, outdate, planned, ready, set_plan_review,
    set_spec_status, without_plan, ALL_IDS, FIRST_IDS,
};
use common::plan_steps::CASES;
use common::Project;

const PLAN_NEXT: Subject = Subject {
    command: "plan",
    id: "SPEC-001",
    level: "plano",
};
const RECORD_PLAN: &str = "vostok plan adjust record-manual SPEC-001";
const WAVE: &str = "vostok task wave show SPEC-001";

fn project_with(build: impl Fn(&Project)) -> Project {
    let project = Project::new();
    build(&project);
    project
}

#[test]
fn ct02_cada_situacao_tem_o_passo_e_o_codigo_da_tabela() {
    PLAN_NEXT.assert_text(&CASES);
}

/// O plano que acabou de sair do template, com tudo por preencher.
#[test]
fn ct02_o_plano_recem_criado_volta_para_a_skill() {
    for (build, action) in [
        (without_plan as fn(&Project), "create"),
        (|p| planned(p, "done", FIRST_IDS), "extend"),
    ] {
        let project = project_with(build);
        passes(&project, &["plan", action, "SPEC-001"]);
        let (code, stdout, _) = run(&project, &PLAN_NEXT.next());
        assert_eq!(code, 3);
        assert!(stdout.contains("#{PLAN_TASKS}\n"), "{stdout}");
        assert!(
            stdout.ends_with("Parar: o plano ainda não está completo\nPróximo: completar o plano pela skill plan-tasks e rodar `vostok plan score SPEC-001`\n"),
            "{stdout}"
        );
    }
}

/// Os comandos entre crases dos passos de `plan-tasks` também são aceitos.
#[test]
fn ct04_o_plano_desatualizado_e_recriado_pelo_comando_citado() {
    let approved = project_with(ready);
    outdate(&approved);
    let extension = project_with(|p| planned(p, "done", FIRST_IDS));
    passes(&extension, &["plan", "extend", "SPEC-001"]);
    outdate(&extension);
    for (project, action) in [(approved, "create"), (extension, "extend")] {
        let command = format!("com `vostok plan {action} SPEC-001`\n");
        let (code, stdout, _) = run(&project, &PLAN_NEXT.next());
        assert_eq!(code, 3);
        assert!(stdout.ends_with(&command), "{stdout}");
        passes(&project, &["plan", action, "SPEC-001"]);
        let (_, after, _) = run(&project, &PLAN_NEXT.next());
        assert!(after.contains("Parar: o plano ainda não está completo\n"));
    }
}

#[test]
fn ct04_o_comando_indicado_e_aceito_e_muda_o_passo() {
    let project = project_with(ready);
    edit_plan(&project);
    PLAN_NEXT.assert_advances(&project, RECORD_PLAN);
    edit_spec(&project);
    PLAN_NEXT.assert_advances(&project, "vostok spec adjust record-manual SPEC-001");

    let project = project_with(detailed);
    PLAN_NEXT.assert_advances(&project, "vostok plan approve mark-planned SPEC-001");
    PLAN_NEXT.assert_accepted(&project, WAVE, 4);

    let project = project_with(|p| planned(p, "done", FIRST_IDS));
    PLAN_NEXT.assert_advances(&project, "vostok plan extend SPEC-001");
}

/// Os códigos 3 e 4 do `task wave show` são o estado da onda, mostrado inteiro; a recusa seria 1.
#[test]
fn ct04_a_onda_indicada_e_mostrada_com_o_codigo_dela() {
    let summary = "vostok/work/tasks/SPEC-001/TASK-01/executivo.md";
    let ready = project_with(|p| planned(p, "approved", ALL_IDS));
    let to_detail = project_with(|p| planned(p, "pending", ALL_IDS));
    write_file(&to_detail, summary, "#{TASK_EXECUTIVE}\n");
    let to_approve = project_with(|p| planned(p, "pending", ALL_IDS));
    for (project, code, state) in [
        (ready, 0, "`vostok task start SPEC-001 TASK-01 "),
        (to_detail, 3, "na onda 1: a detalhar TASK-01\n"),
        (to_approve, 4, "na onda 1: aguardam aprovação TASK-01\n"),
    ] {
        let shown = PLAN_NEXT.assert_accepted(&project, WAVE, code);
        assert!(shown.starts_with("### Onda 1 da SPEC-001\n"), "{shown}");
        assert!(shown.contains(state), "{shown}");
    }
}

#[test]
fn ct05_consultar_nao_muda_arquivo_nem_mostra_a_versao() {
    PLAN_NEXT.assert_read_only(&CASES);
}

#[test]
fn ct06_o_json_traz_as_chaves_e_o_codigo_de_saida() {
    PLAN_NEXT.assert_json(&CASES);
}

#[track_caller]
fn assert_refused(project: &Project, id: &str, message: &str) {
    for args in [&["plan", "next", id][..], &["plan", "next", id, "--json"]] {
        let (code, stdout, stderr) = run(project, args);
        assert_eq!((code, stdout.as_str()), (1, ""), "{id}");
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn cb08_id_malformado_ou_inexistente_sai_com_1() {
    let project = Project::new();
    for id in ["", "abc"] {
        assert_refused(&project, id, &format!("ID de spec inválido: '{id}'"));
    }
    assert_refused(&project, "SPEC-999", "spec SPEC-999 não encontrada");
    assert_eq!(run(&project, &["plan", "next"]).0, 2);
}

#[test]
fn rf02_estado_ilegivel_sai_com_1() {
    let project = project_with(ready);
    set_plan_review(&project, "talvez");
    assert_refused(
        &project,
        "SPEC-001",
        "valor inválido em config/main.yml (review.plan): 'talvez'; use true ou false",
    );
    set_plan_review(&project, "true");
    write_file(&project, "vostok/work/revisoes/SPEC-001.yml", "lixo\n");
    assert_refused(
        &project,
        "SPEC-001",
        "SPEC-001.yml: linha inesperada 'lixo'; corrija ou apague o arquivo",
    );
    set_spec_status(&project, "suspenso");
    assert_refused(&project, "SPEC-001", "a spec SPEC-001 está com status desconhecido: 'suspenso'; corrija o front-matter com um dos status de config/specs.yml");

    let project = project_with(created);
    let record = project
        .harness()
        .join("work/tasks/SPEC-001/TASK-01/registro.md");
    std::fs::remove_file(record).expect("apagar o registro");
    assert_refused(
        &project,
        "SPEC-001",
        "a tarefa TASK-01 não tem o arquivo registro.md: ",
    );
}
