//! Próximo passo da spec: `vostok spec next` (SPEC-113, RF-01, RF-04).

mod aval;
mod common;

use std::slice::from_ref;
use std::time::Duration;

use aval::spec_grant;
use common::detail_fixture::write_file;
use common::finalize_light::{passes, read, run};
use common::next_steps::{edit, Case, Subject};
use common::plan_steps::CASES as PLAN_CASES;
use common::spec_fixture::*;
use common::spec_steps::CASES;
use common::{plan_fixture, project_steps, Project};

const SPEC_NEXT: Subject = Subject {
    command: "spec",
    id: "SPEC-001",
    level: "spec",
};
const COMMAND: &str = "vostok spec next SPEC-001";
const BUILD: &str = "vostok finalize build SPEC-001";
const VALIDATE: [&str; 3] = ["finalize", "validate", "SPEC-001"];

fn project_with(build: impl Fn(&Project)) -> Project {
    let project = Project::new();
    build(&project);
    project
}

/// As situações do `plan next` que não apontam para o próprio `spec next`.
fn answered_by_the_plan() -> Vec<&'static Case> {
    let cases = PLAN_CASES.iter().filter(|case| case.next != COMMAND);
    let cases: Vec<&Case> = cases.collect();
    assert_eq!(cases.len(), 35);
    cases
}

#[test]
fn ct01_cada_situacao_tem_o_passo_e_o_codigo_da_tabela() {
    SPEC_NEXT.assert_text(&CASES);
}

#[test]
fn ct01_com_a_spec_aprovada_a_resposta_e_a_do_plano() {
    for case in answered_by_the_plan() {
        SPEC_NEXT.assert_text(from_ref(case));
    }
}

#[test]
fn ct01_o_conteudo_recem_criado_lista_as_variaveis() {
    let project = project_with(unfilled_content);
    let (code, stdout, _) = run(&project, &SPEC_NEXT.next());
    assert_eq!(code, 3);
    assert!(
        stdout.starts_with("SPEC-001: implemented\nFalta:\n- variável sem preencher: linha "),
        "{stdout}"
    );
    assert!(
        stdout.ends_with("Parar: o conteúdo da finalização está incompleto ou inválido\nPróximo: corrigir no conteúdo o que está em `Falta:` pela skill finalize-spec e conferir com `vostok finalize validate SPEC-001`\n"),
        "{stdout}"
    );
}

#[test]
fn cb02_a_refinada_recem_criada_lista_as_variaveis() {
    let project = project_with(drafted);
    passes(&project, &["spec", "refine", "SPEC-001", "improvement"]);
    let (code, stdout, _) = run(&project, &SPEC_NEXT.next());
    assert_eq!(code, 3);
    assert!(
        stdout.starts_with("SPEC-001: draft\nFalta:\n- variável sem preencher: "),
        "{stdout}"
    );
    assert!(stdout.contains(concat!("#", "{OBJECTIVE}\n")), "{stdout}");
    assert!(
        stdout.ends_with("Parar: a spec refinada está incompleta ou inválida\nPróximo: corrigir o que está em `Falta:` pela skill refine-spec\n"),
        "{stdout}"
    );
}

#[test]
fn ct04_o_comando_indicado_e_aceito_e_muda_o_passo() {
    let project = project_with(filled);
    SPEC_NEXT.assert_advances(&project, "vostok spec mark-refined SPEC-001");
    uncover(&project);
    SPEC_NEXT.assert_advances(&project, "vostok spec adjust record-manual SPEC-001");
}

#[test]
fn ct04_a_finalizacao_avanca_ate_o_arquivamento() {
    for content in [light_content, full_content] {
        let project = project_with(content);
        SPEC_NEXT.assert_advances(&project, BUILD);
        for document in DOCUMENTS {
            date_document(&project, document, Duration::from_secs(1));
            SPEC_NEXT.assert_advances(&project, BUILD);
            remove(&project, document);
            SPEC_NEXT.assert_advances(&project, BUILD);
        }
        SPEC_NEXT.assert_advances(&project, "vostok finalize archive SPEC-001");
    }
}

/// O passo cita o comando entre crases, e o comando é aceito.
#[track_caller]
fn assert_quoted(project: &Project, command: &str) {
    let (_, stdout, _) = run(project, &SPEC_NEXT.next());
    assert!(stdout.contains(&format!("`{command}`")), "{stdout}");
    let args: Vec<&str> = command.split_whitespace().skip(1).collect();
    passes(project, &args);
}

#[test]
fn ct04_os_comandos_citados_nas_paradas_sao_aceitos() {
    let project = project_with(refined);
    change_ids(&project);
    set_spec_review(&project, "true");
    assert_quoted(&project, "vostok review brief spec SPEC-001");
    review(&project);
    assert_quoted(&project, "vostok spec impact SPEC-001");
    assert_quoted(&project, "vostok spec approve validate SPEC-001");
    let project = project_with(implemented);
    assert_quoted(&project, "vostok finalize create SPEC-001");
}

#[test]
fn ct04_o_spec_next_indicado_pelo_plano_e_pelo_projeto_e_aceito() {
    let plan = Subject {
        command: "plan",
        id: "SPEC-001",
        level: "plano",
    };
    for (build, first_line, code) in [
        (drafted as fn(&Project), "SPEC-001: draft\n", 3),
        (refined, "SPEC-001: refined\n", 4),
        (implemented, "SPEC-001: implemented\n", 4),
    ] {
        let project = project_with(build);
        let shown = plan.assert_accepted(&project, COMMAND, code);
        assert!(shown.starts_with(first_line), "{shown}");
    }
    let parent = Subject {
        command: "project",
        id: "PRJ-001",
        level: "projeto",
    };
    let project = project_with(|p| project_steps::running(p, "approved", "planned", "archived"));
    let shown = parent.assert_accepted(&project, COMMAND, 0);
    assert_eq!(
        shown,
        "SPEC-001: planned\nPróximo: vostok task wave show SPEC-001\n"
    );
}

#[test]
fn ct05_consultar_nao_muda_arquivo_nem_mostra_a_versao() {
    SPEC_NEXT.assert_read_only(&CASES);
}

/// Conteúdo com problema não conta como validação, e conteúdo válido não zera a contagem.
#[test]
fn ct05_consultar_nao_conta_como_validacao() {
    let project = project_with(full_content);
    let good = read(&project, CONTENT);
    let write_draft = |number: u32| {
        let row = format!("| CA-02 | rascunho {number} | - |");
        write_file(&project, CONTENT, &good.replace(CRITERION, &row));
    };
    let validate = |number: u32, stops: bool| {
        write_draft(number);
        let (code, _, stderr) = run(&project, &VALIDATE);
        assert_eq!(code, 1);
        assert_eq!(stderr.contains("Parar: a validação falhou 3 vezes"), stops);
    };
    validate(1, false);
    for number in [2, 3, 4] {
        write_draft(number);
        assert_eq!(run(&project, &SPEC_NEXT.next()).0, 3);
    }
    validate(5, false);
    write_file(&project, CONTENT, &good);
    assert_eq!(run(&project, &SPEC_NEXT.next()).0, 0);
    validate(6, true);
}

#[test]
fn ct06_o_json_traz_as_chaves_e_o_codigo_de_saida() {
    SPEC_NEXT.assert_json(&CASES);
}

#[test]
fn ct06_o_json_da_spec_aprovada_traz_o_passo_do_plano() {
    for case in answered_by_the_plan() {
        SPEC_NEXT.assert_json(from_ref(case));
    }
}

#[track_caller]
fn assert_refused(project: &Project, id: &str, message: &str) {
    for args in [&["spec", "next", id][..], &["spec", "next", id, "--json"]] {
        let (code, stdout, stderr) = run(project, args);
        assert_eq!((code, stdout.as_str()), (1, ""), "{id}");
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn cb08_id_malformado_inexistente_ou_de_tarefa_avulsa_sai_com_1() {
    let project = Project::new();
    for id in ["", "abc"] {
        assert_refused(&project, id, &format!("ID de spec inválido: '{id}'"));
    }
    assert_refused(&project, "SPEC-999", "spec SPEC-999 não encontrada");
    assert_refused(
        &project,
        "QT-001",
        "QT-001 é uma tarefa avulsa, não uma spec; use: vostok task load QT-001",
    );
    assert_eq!(run(&project, &["spec", "next"]).0, 2);
}

#[test]
fn rf01_estado_ilegivel_sai_com_1() {
    let project = project_with(refined);
    let refuses = |message: &str| assert_refused(&project, "SPEC-001", message);
    set_spec_review(&project, "talvez");
    refuses("valor inválido em config/main.yml (review.spec): 'talvez'; use true ou false");
    set_spec_review(&project, "true");
    write_file(&project, "vostok/work/revisoes/SPEC-001.yml", "lixo\n");
    refuses("SPEC-001.yml: linha inesperada 'lixo'; corrija ou apague o arquivo");
    edit(&project, SPEC, "status: refined", "status: suspenso");
    refuses("a spec SPEC-001 está com status desconhecido: 'suspenso'; corrija o front-matter com um dos status de config/specs.yml");
    write_file(&project, SPEC, "sem front-matter\n");
    refuses("a refinada de SPEC-001 não foi encontrada em ");
    refuses("work/specs/refined; restaure o arquivo");

    let project = project_with(drafted);
    write_file(&project, SPEC, "sem front-matter\n");
    assert_refused(&project, "SPEC-001", "work/specs/refined/SPEC-001-exemplo.md não pôde ser lido como a refinada de SPEC-001; corrija o front-matter dele");
}

#[test]
fn rf01_finalizacao_impossivel_sai_com_1() {
    let project = project_with(implemented);
    let state = "vostok/work/tasks/SPEC-001/TASK-01/estado.yml";
    edit(&project, state, "status: done", "status: approved");
    assert_refused(
        &project,
        "SPEC-001",
        "a spec SPEC-001 não pode ser finalizada:\n  - TASK-01: status 'approved', não 'done'",
    );
    let project = project_with(implemented);
    let tasks = project.root().join("vostok/work/tasks/SPEC-001");
    std::fs::remove_dir_all(tasks).expect("apagar as tarefas");
    assert_refused(
        &project,
        "SPEC-001",
        "a spec SPEC-001 não pode ser finalizada:\n  - nenhuma tarefa encontrada em ",
    );
    let project = project_with(light_content);
    let content = project.root().join(CONTENT);
    std::fs::write(content, [0xff, 0xfe]).expect("gravar o conteúdo ilegível");
    assert_refused(&project, "SPEC-001", "não foi possível ler ");
    assert_refused(
        &project,
        "SPEC-001",
        "work/finalize/SPEC-001/content.md: stream did not contain valid UTF-8",
    );
}

/// O passo da spec e o portão do aval levam à mesma skill.
#[test]
fn rf01_a_skill_e_a_do_conduct_next() {
    for (build, skill) in [
        (drafted as fn(&Project), "refine-spec"),
        (refined, "approve-spec"),
        (plan_fixture::without_plan, "plan-tasks"),
        (plan_fixture::ready, "approve-plan"),
    ] {
        let project = project_with(build);
        spec_grant(&project, "SPEC-001", "implemented");
        let (_, stdout, _) = run(&project, &["spec", "next", "SPEC-001", "--json"]);
        let value: serde_json::Value = serde_json::from_str(&stdout).expect("JSON válido");
        assert_eq!(value["skill"], skill);
        let shown = passes(&project, &["conduct", "next", "SPEC-001"]);
        let expected = format!("Próximo: {skill} SPEC-001\n");
        assert!(shown.starts_with(&expected), "{shown}");
    }
}
