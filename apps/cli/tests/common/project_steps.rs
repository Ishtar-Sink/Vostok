//! Um projeto em cada linha de "Passos do projeto", com a saída esperada do `project next` (SPEC-113).

use std::fs;

use vostok::commands::project::decomposition_hash;
use vostok::harness::Harness;

use super::detail_fixture::write_file;
use super::finalize_light::{passes, read};
use super::questions::{question_block, round_of, write_round};
use super::Project;

const FOLDER: &str = "vostok/work/projects/PRJ-001";
const EMPTY_SPEC: &str = "| - | - | - | - | - | - | - | - | - |";
const EMPTY_QUESTION: &str = "| - | - | - | - |";
const OPEN_QUESTION: &str = "| 1 | Qual banco? | P-01 | aberta |";
const PAUSE: &str = "paused_at: 2026-12-01T10:00:00Z\npaused_reason: \"sem verba\"\n";
const BRIEF: [(&str, &str); 4] = [
    (
        "_O resultado que o projeto entrega e para quem._",
        "Vender.",
    ),
    ("_O que entra no projeto, em itens curtos._", "Catálogo."),
    (
        "_O que fica de fora, para as specs não invadirem._",
        "Frete.",
    ),
    ("| - | - |", "| RP-01 | Listar produtos |"),
];
/// A P-01 depende da P-02: a SPEC-002 vem antes da SPEC-001 na ordem das ondas.
const REVERSED: [(&str, &str, &str); 2] = [("P-01", "P-02", "SPEC-001"), ("P-02", "-", "SPEC-002")];

pub struct Case {
    pub name: &'static str,
    pub build: fn(&Project),
    pub status: &'static str,
    pub missing: &'static [&'static str],
    pub stop: Option<&'static str>,
    pub next: &'static str,
    pub skill: Option<&'static str>,
    pub code: i32,
}

fn replace(project: &Project, file: &str, from: &str, to: &str) {
    let path = format!("{FOLDER}/{file}");
    let content = read(project, &path);
    assert!(content.contains(from), "falta {from:?} em:\n{content}");
    write_file(project, &path, &content.replacen(from, to, 1));
}

/// Projeto em `draft` com o brief preenchido e as propostas dadas por (ID, "Depende de", "Spec").
pub fn drafted(project: &Project, rows: &[(&str, &str, &str)]) {
    passes(project, &["project", "new", "Loja"]);
    for (from, to) in BRIEF {
        replace(project, "projeto.md", from, to);
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|(id, depends, spec)| {
            format!(
                "| {id} | Spec {id} | feature | objetivo | fora | RP-01 | {depends} | 1 | {spec} |"
            )
        })
        .collect();
    replace(project, "decomposicao.md", EMPTY_SPEC, &lines.join("\n"));
}

/// Leva o projeto ao status, com o hash da decomposição atual registrado.
pub fn enter(project: &Project, status: &str) {
    let harness = Harness::locate(project.root()).expect("achar o harness");
    let hash = decomposition_hash(&harness, "PRJ-001").expect("calcular o hash");
    replace(
        project,
        "estado.yml",
        "status: draft",
        &format!("status: {status}"),
    );
    let recorded = format!("decomposition_hash: {hash}");
    replace(project, "estado.yml", "decomposition_hash: null", &recorded);
}

pub fn child(project: &Project, id: &str, status: &str) {
    let path = match status {
        "draft" => format!("vostok/work/specs/draft/{id}-filha.md"),
        "archived" | "cancelled" => format!("vostok/work/.archive/{id}/spec.md"),
        _ => format!("vostok/work/specs/refined/{id}-filha.md"),
    };
    let text = format!(
        "---\nid: {id}\ntitle: \"Filha {id}\"\nstatus: {status}\nparent: PRJ-001\n---\n\n# Filha\n"
    );
    write_file(project, &path, &text);
}

/// Projeto no status com a SPEC-001 e a SPEC-002, nos status dados.
pub fn running(project: &Project, status: &str, first: &str, second: &str) {
    drafted(project, &REVERSED);
    child(project, "SPEC-001", first);
    child(project, "SPEC-002", second);
    enter(project, status);
}

pub fn edit_by_hand(project: &Project) {
    replace(
        project,
        "decomposicao.md",
        "| objetivo |",
        "| objetivo revisto |",
    );
}

fn pause(project: &Project) {
    let path = project.root().join(FOLDER).join("estado.yml");
    let state = fs::read_to_string(&path).expect("ler o estado");
    fs::write(&path, state + PAUSE).expect("gravar o estado");
}

/// A Q-01 fica respondida, a Q-02 em rever e a Q-03 pendente.
fn ask(project: &Project) {
    let blocks = [
        question_block("Um?", ""),
        question_block("Dois?", "{ pergunta: Q-01 }"),
        question_block("Tres?", ""),
    ];
    write_round(project, "PRJ-001", &round_of(1, &blocks)).success();
    for (id, option) in [("Q-01", "A"), ("Q-02", "A"), ("Q-01", "B")] {
        let args = ["question", "answer", "PRJ-001", id, "--opcao", option];
        passes(project, &args);
    }
}

pub const CASES: [Case; 21] = [
    Case {
        name: "arquivado",
        build: |p| {
            running(p, "closed", "archived", "archived");
            passes(p, &["project", "archive", "PRJ-001"]);
        },
        status: "archived",
        missing: &[],
        stop: None,
        next: "nada a fazer",
        skill: None,
        code: 0,
    },
    Case {
        name: "fechado, com a pausa antiga",
        build: |p| {
            running(p, "closed", "archived", "archived");
            pause(p);
        },
        status: "closed",
        missing: &[],
        stop: Some("o projeto está fechado e só falta arquivar"),
        next: "perguntar ao usuário se o projeto pode ser arquivado e, com o sim, rodar `vostok project archive PRJ-001`",
        skill: None,
        code: 4,
    },
    Case {
        name: "pausado",
        build: |p| {
            running(p, "approved", "draft", "refined");
            pause(p);
        },
        status: "approved",
        missing: &[],
        stop: Some("o projeto está pausado desde 2026-12-01T10:00:00Z: sem verba"),
        next: "perguntar ao usuário se retoma o projeto e, com o sim, rodar `vostok project resume PRJ-001`",
        skill: Some("adjust-project"),
        code: 4,
    },
    Case {
        name: "recém-criado",
        build: |p| {
            passes(p, &["project", "new", "Loja"]);
        },
        status: "draft",
        missing: &[
            "projeto.md: seção \"Objetivo\" sem conteúdo",
            "projeto.md: seção \"Escopo\" sem conteúdo",
            "projeto.md: seção \"Fora do escopo\" sem conteúdo",
            "projeto.md: nenhum requisito RP-NN",
            "decomposicao.md não tem specs propostas",
        ],
        stop: Some("o brief ou a decomposição está incompleto"),
        next: "completar o que está em `Falta:` pela skill decompose-project",
        skill: Some("decompose-project"),
        code: 3,
    },
    Case {
        name: "rascunho inválido, com pergunta aberta",
        build: |p| {
            drafted(p, &[("P-01", "P-09", "-")]);
            replace(p, "decomposicao.md", EMPTY_QUESTION, OPEN_QUESTION);
        },
        status: "draft",
        missing: &[
            "P-01 depende de P-09, que não está na decomposição",
            "pergunta aberta 1: Qual banco?",
        ],
        stop: Some("o brief ou a decomposição está incompleto"),
        next: "completar o que está em `Falta:` pela skill decompose-project",
        skill: Some("decompose-project"),
        code: 3,
    },
    Case {
        name: "rascunho com pergunta aberta",
        build: |p| {
            drafted(p, &[("P-01", "-", "-")]);
            replace(p, "decomposicao.md", EMPTY_QUESTION, OPEN_QUESTION);
        },
        status: "draft",
        missing: &["pergunta aberta 1: Qual banco?"],
        stop: Some("a decomposição tem pergunta sem resposta"),
        next: "perguntar ao usuário as perguntas abertas e gravar as respostas pela skill decompose-project",
        skill: Some("decompose-project"),
        code: 4,
    },
    Case {
        name: "rascunho pronto",
        build: |p| drafted(p, &[("P-01", "-", "-")]),
        status: "draft",
        missing: &[],
        stop: None,
        next: "vostok project mark-proposed PRJ-001",
        skill: None,
        code: 0,
    },
    Case {
        name: "proposto e editado à mão",
        build: |p| {
            drafted(p, &[("P-01", "-", "-")]);
            enter(p, "proposed");
            edit_by_hand(p);
        },
        status: "proposed",
        missing: &[],
        stop: None,
        next: "vostok project adjust record-manual PRJ-001",
        skill: None,
        code: 0,
    },
    Case {
        name: "aprovado e editado à mão, com filha em rascunho",
        build: |p| {
            running(p, "approved", "draft", "refined");
            edit_by_hand(p);
        },
        status: "approved",
        missing: &[],
        stop: None,
        next: "vostok project adjust record-manual PRJ-001",
        skill: None,
        code: 0,
    },
    Case {
        name: "proposto inválido",
        build: |p| {
            drafted(p, &[("P-01", "P-09", "-")]);
            enter(p, "proposed");
        },
        status: "proposed",
        missing: &["P-01 depende de P-09, que não está na decomposição"],
        stop: Some("a decomposição tem problemas"),
        next: "corrigir o que está em `Falta:` pela skill adjust-project",
        skill: Some("adjust-project"),
        code: 3,
    },
    Case {
        name: "proposto e pronto",
        build: |p| {
            drafted(p, &[("P-01", "-", "-")]);
            enter(p, "proposed");
        },
        status: "proposed",
        missing: &[],
        stop: Some("a decomposição espera a aprovação do usuário"),
        next: "mostrar ao usuário a decomposição e a versão de `vostok project validate PRJ-001`, perguntar se aprova e, com o sim, rodar `vostok project approve PRJ-001 --version <versão mostrada ao usuário>`",
        skill: Some("approve-project"),
        code: 4,
    },
    Case {
        name: "aprovado com filha em rascunho e perguntas abertas",
        build: |p| {
            running(p, "approved", "draft", "planned");
            ask(p);
        },
        status: "approved",
        missing: &[
            "pergunta Q-02 (rever): Dois?",
            "pergunta Q-03 (pendente): Tres?",
            "SPEC-001 está em draft",
        ],
        stop: Some("o refinamento espera a resposta do usuário"),
        next: "perguntar ao usuário a primeira pergunta aberta (`vostok question show PRJ-001 Q-02`) e gravar a resposta pela skill refine-project",
        skill: Some("refine-project"),
        code: 4,
    },
    Case {
        name: "aprovado com a refinada ainda não marcada",
        build: |p| {
            running(p, "approved", "refined", "archived");
            child(p, "SPEC-001", "draft");
        },
        status: "approved",
        missing: &["SPEC-001 está em draft"],
        stop: Some("há spec filha em rascunho"),
        next: "refinar as filhas em rascunho pela skill refine-project",
        skill: Some("refine-project"),
        code: 3,
    },
    Case {
        name: "pronto para o clear",
        build: |p| running(p, "approved", "refined", "approved"),
        status: "approved",
        missing: &[],
        stop: Some("todas as specs filhas estão prontas para o clear"),
        next: "perguntar ao usuário se o projeto pode ir a clear e, com o sim, rodar `vostok project mark-clear PRJ-001`",
        skill: Some("refine-project"),
        code: 4,
    },
    Case {
        name: "aprovado com pendência antes do clear",
        build: |p| {
            running(p, "approved", "refined", "approved");
            replace(p, "projeto.md", "| - | Nenhuma | - |", "| 1 | Qual frete? | - |");
        },
        status: "approved",
        missing: &["PRJ-001: pendência aberta: Qual frete?"],
        stop: Some("falta resolver o que impede o clear"),
        next: "resolver o que está em `Falta:`, as specs pela skill adjust-spec e o projeto pela skill adjust-project",
        skill: Some("adjust-project"),
        code: 3,
    },
    Case {
        name: "aprovado com spec em execução",
        build: |p| running(p, "approved", "refined", "planned"),
        status: "approved",
        missing: &[],
        stop: None,
        next: "vostok spec next SPEC-002",
        skill: None,
        code: 0,
    },
    Case {
        name: "aprovado com a primeira da ordem arquivada",
        build: |p| running(p, "approved", "refined", "archived"),
        status: "approved",
        missing: &[],
        stop: None,
        next: "vostok spec next SPEC-001",
        skill: None,
        code: 0,
    },
    Case {
        name: "clear com spec aberta só fora da decomposição",
        build: |p| {
            running(p, "clear", "archived", "archived");
            child(p, "SPEC-003", "approved");
        },
        status: "clear",
        missing: &[],
        stop: None,
        next: "vostok spec next SPEC-003",
        skill: None,
        code: 0,
    },
    Case {
        name: "aprovado com spec citada que não existe",
        build: |p| {
            drafted(p, &REVERSED);
            child(p, "SPEC-001", "archived");
            enter(p, "approved");
        },
        status: "approved",
        missing: &["SPEC-002 citada em decomposicao.md não foi encontrada"],
        stop: Some("a decomposição cita spec que não existe"),
        next: "resolver o que está em `Falta:` pela skill adjust-project",
        skill: Some("adjust-project"),
        code: 3,
    },
    Case {
        name: "aprovado com tudo arquivado ou cancelado",
        build: |p| running(p, "approved", "archived", "cancelled"),
        status: "approved",
        missing: &[],
        stop: Some("nenhuma spec filha está aberta"),
        next: "perguntar ao usuário se o projeto pode ser fechado e, com o sim, rodar `vostok project close PRJ-001`",
        skill: None,
        code: 4,
    },
    Case {
        name: "clear com tudo arquivado",
        build: |p| running(p, "clear", "archived", "archived"),
        status: "clear",
        missing: &[],
        stop: Some("nenhuma spec filha está aberta"),
        next: "perguntar ao usuário se o projeto pode ser fechado e, com o sim, rodar `vostok project close PRJ-001`",
        skill: None,
        code: 4,
    },
];
