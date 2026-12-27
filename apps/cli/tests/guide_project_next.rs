//! Próximo passo do projeto: `vostok project next` (SPEC-113, RF-03, RF-04).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::finalize_light::{passes, run};
use common::project_steps::{child, drafted, edit_by_hand, enter, running, Case, CASES};
use common::Project;
use vostok::support::sha256_hex;

const NEXT: [&str; 3] = ["project", "next", "PRJ-001"];
const VERSION_LENGTH: usize = 12;

fn built(case: &Case) -> Project {
    println!("\n# {}", case.name);
    let project = Project::new();
    (case.build)(&project);
    project
}

fn expected_text(case: &Case) -> String {
    let mut text = format!("PRJ-001: {}\n", case.status);
    if !case.missing.is_empty() {
        text.push_str(&format!("Falta:\n- {}\n", case.missing.join("\n- ")));
    }
    if let Some(stop) = case.stop {
        text.push_str(&format!("Parar: {stop}\n"));
    }
    text + &format!("Próximo: {}\n", case.next)
}

fn files(dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).expect("ler a pasta") {
        let path = entry.expect("ler o item da pasta").path();
        if path.is_dir() {
            files(&path, found);
        } else {
            let bytes = fs::read(&path).expect("ler o arquivo");
            found.insert(path, bytes);
        }
    }
}

fn harness_files(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    files(&project.harness(), &mut found);
    found
}

/// O início dos hashes do estado e o da `decomposicao.md`, no tamanho da versão mostrada.
fn versions(files: &BTreeMap<PathBuf, Vec<u8>>) -> Vec<String> {
    let project_file = |name: &str| {
        let found = files
            .iter()
            .find(|(path, _)| path.ends_with(Path::new("PRJ-001").join(name)));
        found.expect("arquivo do projeto").1
    };
    let state = String::from_utf8(project_file("estado.yml").clone()).expect("estado em UTF-8");
    let recorded = state
        .lines()
        .filter_map(|line| line.split_once("_hash: "))
        .map(|(_, hash)| hash.to_string())
        .filter(|hash| hash != "null");
    recorded
        .chain([sha256_hex(project_file("decomposicao.md"))])
        .map(|hash| hash[..VERSION_LENGTH].to_string())
        .collect()
}

#[test]
fn ct03_cada_situacao_tem_o_passo_e_o_codigo_da_tabela() {
    for case in &CASES {
        let project = built(case);
        let (code, stdout, stderr) = run(&project, &NEXT);
        assert_eq!(stdout, expected_text(case), "{}: {stderr}", case.name);
        assert_eq!(code, case.code, "{}", case.name);
    }
}

#[test]
fn ct03_projeto_aprovado_sem_filhas_diz_o_que_falta_para_o_clear() {
    let project = Project::new();
    drafted(&project, &[("P-01", "-", "-")]);
    enter(&project, "approved");
    let (code, stdout, _) = run(&project, &NEXT);
    assert_eq!(code, 3);
    assert!(
        stdout.starts_with("PRJ-001: approved\nFalta:\n- o projeto não tem specs filhas\n"),
        "{stdout}"
    );
}

/// Roda o comando do `Próximo:`, que tem de ser aceito, e exige outro passo depois dele.
#[track_caller]
fn assert_advances(project: &Project, command: &str) {
    let stdout = passes(project, &NEXT);
    let next = |text: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix("Próximo: "));
        line.expect("linha do próximo passo").to_string()
    };
    let indicated = next(&stdout);
    assert_eq!(indicated, command);
    let args: Vec<&str> = indicated.split_whitespace().skip(1).collect();
    passes(project, &args);
    let (_, after, _) = run(project, &NEXT);
    assert_ne!(next(&after), indicated);
}

#[test]
fn ct04_o_comando_indicado_e_aceito_e_muda_o_passo() {
    let manual = "vostok project adjust record-manual PRJ-001";
    let project = Project::new();
    drafted(&project, &[("P-01", "-", "-")]);
    assert_advances(&project, "vostok project mark-proposed PRJ-001");
    edit_by_hand(&project);
    assert_advances(&project, manual);

    let project = Project::new();
    running(&project, "approved", "refined", "approved");
    edit_by_hand(&project);
    assert_advances(&project, manual);
}

#[test]
fn ct05_consultar_nao_muda_arquivo_nem_mostra_a_versao() {
    for case in &CASES {
        let project = built(case);
        let before = harness_files(&project);
        for args in [&NEXT[..], &["project", "next", "PRJ-001", "--json"]] {
            let (code, stdout, stderr) = run(&project, args);
            assert_eq!(code, case.code, "{}: {stderr}", case.name);
            for version in versions(&before) {
                assert!(!stdout.contains(&version), "{}: {stdout}", case.name);
                assert!(!stderr.contains(&version), "{}: {stderr}", case.name);
            }
        }
        assert!(harness_files(&project) == before, "{}: mudou", case.name);
    }
}

#[test]
fn ct06_o_json_traz_as_chaves_e_o_codigo_de_saida() {
    for case in &CASES {
        let project = built(case);
        let (code, stdout, _) = run(&project, &["project", "next", "PRJ-001", "--json"]);
        let value: serde_json::Value = serde_json::from_str(&stdout).expect("JSON válido");
        assert_eq!(
            value,
            serde_json::json!({
                "id": "PRJ-001",
                "nivel": "projeto",
                "status": case.status,
                "falta": case.missing,
                "parar": case.stop,
                "proximo": case.next,
                "skill": case.skill,
                "codigo": code,
            }),
            "{}",
            case.name
        );
        assert_eq!(code, case.code, "{}", case.name);
    }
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
    let (code, _, stderr) = run(&project, &NEXT);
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
    let (code, _, stderr) = run(&project, &NEXT);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("dependência circular entre as specs propostas: P-01, P-02; corrija a decomposição pela skill adjust-project"),
        "{stderr}"
    );
}
