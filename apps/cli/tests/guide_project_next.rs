//! Próximo passo do projeto: `vostok project next` (SPEC-113, RF-03, RF-04).

mod common;

use common::finalize_light::run;
use common::next_steps::Subject;
use common::project_steps::{child, drafted, edit_by_hand, enter, running, CASES};
use common::Project;

const PROJECT: Subject = Subject {
    command: "project",
    id: "PRJ-001",
    level: "projeto",
};

#[test]
fn ct03_cada_situacao_tem_o_passo_e_o_codigo_da_tabela() {
    PROJECT.assert_text(&CASES);
}

#[test]
fn ct03_projeto_aprovado_sem_filhas_diz_o_que_falta_para_o_clear() {
    let project = Project::new();
    drafted(&project, &[("P-01", "-", "-")]);
    enter(&project, "approved");
    let (code, stdout, _) = run(&project, &PROJECT.next());
    assert_eq!(code, 3);
    assert!(
        stdout.starts_with("PRJ-001: approved\nFalta:\n- o projeto não tem specs filhas\n"),
        "{stdout}"
    );
}

#[test]
fn ct04_o_comando_indicado_e_aceito_e_muda_o_passo() {
    let manual = "vostok project adjust record-manual PRJ-001";
    let project = Project::new();
    drafted(&project, &[("P-01", "-", "-")]);
    PROJECT.assert_advances(&project, "vostok project mark-proposed PRJ-001");
    edit_by_hand(&project);
    PROJECT.assert_advances(&project, manual);

    let project = Project::new();
    running(&project, "approved", "refined", "approved");
    edit_by_hand(&project);
    PROJECT.assert_advances(&project, manual);
}

#[test]
fn ct05_consultar_nao_muda_arquivo_nem_mostra_a_versao() {
    PROJECT.assert_read_only(&CASES);
}

#[test]
fn ct06_o_json_traz_as_chaves_e_o_codigo_de_saida() {
    PROJECT.assert_json(&CASES);
}

#[test]
fn cb08_id_malformado_ou_inexistente_sai_com_1() {
    let project = Project::new();
    for (id, message) in [
        ("abc", "ID de projeto inválido: 'abc'"),
        ("PRJ-999", "projeto PRJ-999 não encontrado"),
    ] {
        let (code, stdout, stderr) = run(&project, &["project", "next", id]);
        assert_eq!((code, stdout.as_str()), (1, ""), "{id}");
        assert!(stderr.contains(message), "{stderr}");
    }
    assert_eq!(run(&project, &["project", "next"]).0, 2);
}

#[test]
fn rf03_status_desconhecido_e_ciclo_saem_com_1() {
    let project = Project::new();
    drafted(&project, &[("P-01", "-", "-")]);
    enter(&project, "suspenso");
    let (code, _, stderr) = run(&project, &PROJECT.next());
    assert_eq!(code, 1);
    assert!(
        stderr.contains("status desconhecido: 'suspenso'"),
        "{stderr}"
    );

    let project = Project::new();
    drafted(
        &project,
        &[("P-01", "P-02", "SPEC-001"), ("P-02", "P-01", "-")],
    );
    child(&project, "SPEC-001", "planned");
    enter(&project, "approved");
    let (code, _, stderr) = run(&project, &PROJECT.next());
    assert_eq!(code, 1);
    assert!(
        stderr.contains("dependência circular entre as specs propostas: P-01, P-02; corrija a decomposição pela skill adjust-project"),
        "{stderr}"
    );
}
