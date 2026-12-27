//! Uma spec em cada situação da ordem de decisão, com a saída esperada do `spec next` (SPEC-113).
//! O número no nome é o da linha na ordem de decisão.

use std::time::Duration;

use super::finalize_light::passes;
use super::next_steps::{edit, Case};
use super::spec_fixture::*;

const RUN: Case = Case {
    name: "",
    build: |_| {},
    status: "refined",
    missing: &[],
    stop: None,
    next: "",
    skill: None,
    code: 0,
};
const INCOMPLETE: Case = Case {
    status: "draft",
    stop: Some("a spec refinada está incompleta ou inválida"),
    next: "corrigir o que está em `Falta:` pela skill refine-spec",
    skill: Some("refine-spec"),
    code: 3,
    ..RUN
};
const RECORD: Case = Case {
    next: "vostok spec adjust record-manual SPEC-001",
    ..RUN
};
const REVIEW: Case = Case {
    stop: Some("a versão atual da spec não tem revisão registrada"),
    next: "rodar `vostok review brief spec SPEC-001`, passar o roteiro ao revisor e gravar a resposta com `vostok review record spec SPEC-001`",
    code: 3,
    ..RUN
};
const PENDING: Case = Case {
    missing: &["pendência aberta: 2"],
    stop: Some("a spec tem pendência sem resposta"),
    next: "perguntar ao usuário a pendência 2 e ajustar pela skill adjust-spec",
    skill: Some("adjust-spec"),
    code: 4,
    ..RUN
};
const APPROVAL: Case = Case {
    stop: Some("a spec espera a aprovação do usuário"),
    next: "mostrar ao usuário a spec e a versão de `vostok spec approve validate SPEC-001`, perguntar se aprova e, com o sim, rodar `vostok spec approve approve SPEC-001 --version <versão mostrada ao usuário>`",
    skill: Some("approve-spec"),
    code: 4,
    ..RUN
};
const FIX_CONTENT: Case = Case {
    status: "implemented",
    stop: Some("o conteúdo da finalização está incompleto ou inválido"),
    next: "corrigir no conteúdo o que está em `Falta:` pela skill finalize-spec e conferir com `vostok finalize validate SPEC-001`",
    skill: Some("finalize-spec"),
    code: 3,
    ..RUN
};
const BUILD: Case = Case {
    status: "implemented",
    next: "vostok finalize build SPEC-001",
    ..RUN
};
const ARCHIVE: Case = Case {
    status: "implemented",
    next: "vostok finalize archive SPEC-001",
    ..RUN
};
const QUESTION: &str = "| 2 | Qual banco? | A ou B |";

pub const CASES: [Case; 28] = [
    Case {
        name: "01 rascunho sem refinada",
        build: drafted,
        status: "draft",
        stop: Some("a spec ainda não foi refinada"),
        next: "refinar pela skill refine-spec, com `vostok spec refine SPEC-001 <tipo>`",
        skill: Some("refine-spec"),
        code: 3,
        ..RUN
    },
    Case {
        name: "02 refinada com variável por preencher",
        build: |p| {
            filled(p);
            edit(p, SPEC, "\nObjetivo.\n", concat!("\n#", "{OBJECTIVE}\n"));
        },
        missing: &[concat!("variável sem preencher: 22:#", "{OBJECTIVE}")],
        ..INCOMPLETE
    },
    Case {
        name: "02 refinada inválida, ainda não marcada",
        build: |p| {
            filled(p);
            uncover(p);
        },
        missing: &["RF-02 não aparece em 'Casos de teste'"],
        ..INCOMPLETE
    },
    Case {
        name: "03 refinada válida, ainda não marcada",
        build: filled,
        status: "draft",
        next: "vostok spec mark-refined SPEC-001",
        ..RUN
    },
    Case {
        name: "04 refinada editada à mão, com problema",
        build: |p| {
            refined(p);
            uncover(p);
        },
        ..RECORD
    },
    Case {
        name: "05 refinada inválida, com pendência e sem revisão",
        build: |p| {
            refined(p);
            uncover(p);
            ask(p, QUESTION);
            record(p);
            set_spec_review(p, "true");
        },
        missing: &["RF-02 não aparece em 'Casos de teste'", "pendência aberta: 2"],
        stop: Some("a spec tem problemas de validação"),
        next: "corrigir o que está em `Falta:` pela skill adjust-spec",
        skill: Some("adjust-spec"),
        code: 3,
        ..RUN
    },
    Case {
        name: "06 refinada sem revisão, com pendência",
        build: |p| {
            refined(p);
            ask(p, QUESTION);
            record(p);
            set_spec_review(p, "true");
        },
        missing: &["pendência aberta: 2"],
        ..REVIEW
    },
    Case {
        name: "06 refinada com a revisão vencida",
        build: |p| {
            refined(p);
            set_spec_review(p, "true");
            review(p);
            edit(p, SPEC, "\nObjetivo.\n", "\nOutro objetivo.\n");
            record(p);
        },
        ..REVIEW
    },
    Case {
        name: "06 reaprovação sem revisão",
        build: |p| {
            refined(p);
            change_ids(p);
            set_spec_review(p, "true");
        },
        ..REVIEW
    },
    Case {
        name: "07 refinada com uma pendência",
        build: |p| {
            refined(p);
            ask(p, QUESTION);
            record(p);
        },
        ..PENDING
    },
    Case {
        name: "07 reaprovação com três pendências",
        build: |p| {
            refined(p);
            ask(p, "| 1 | Um? | - |\n| 2 | Dois? | - |\n| 3 | Três? | - |");
            record(p);
            change_ids(p);
        },
        missing: &["pendência aberta: 1", "pendência aberta: 2", "pendência aberta: 3"],
        next: "perguntar ao usuário as pendências 1, 2 e 3 e ajustar pela skill adjust-spec",
        ..PENDING
    },
    Case {
        name: "08 reaprovação",
        build: |p| {
            refined(p);
            change_ids(p);
        },
        stop: Some("a spec foi ajustada depois de planejada e espera a reaprovação do usuário"),
        next: "mostrar ao usuário a spec, o impacto de `vostok spec impact SPEC-001` e a versão de `vostok spec approve validate SPEC-001`, perguntar se aprova e, com o sim, rodar `vostok spec approve approve SPEC-001 --version <versão mostrada ao usuário>`",
        ..APPROVAL
    },
    Case {
        name: "09 refinada pronta",
        build: refined,
        ..APPROVAL
    },
    Case {
        name: "09 refinada pronta e revisada",
        build: |p| {
            refined(p);
            set_spec_review(p, "true");
            review(p);
        },
        ..APPROVAL
    },
    Case {
        name: "10 implementada sem conteúdo",
        build: implemented,
        status: "implemented",
        stop: Some("a spec está implementada e espera a finalização"),
        next: "perguntar ao usuário se a spec pode ser finalizada e, com o sim, seguir a skill finalize-spec, a partir de `vostok finalize create SPEC-001`",
        skill: Some("finalize-spec"),
        code: 4,
        ..RUN
    },
    Case {
        name: "11 conteúdo sem um critério",
        build: |p| {
            full_content(p);
            edit(p, CONTENT, CRITERION, "");
        },
        missing: &["Mapa de cobertura (Evidências): falta CA-02"],
        ..FIX_CONTENT
    },
    Case {
        name: "12 conteúdo leve com problema",
        build: |p| {
            light_content(p);
            let evidence = "vostok/work/tasks/SPEC-001/TASK-01/evidencias/saida.txt";
            remove(p, evidence);
        },
        missing: &["TASK-01: evidência ausente: vostok/work/tasks/SPEC-001/TASK-01/evidencias/saida.txt"],
        stop: Some("o conteúdo montado pela CLI tem problemas"),
        next: "resolver a origem do que está em `Falta:`, sem editar o conteúdo, pela skill finalize-spec e conferir com `vostok finalize validate SPEC-001`",
        ..FIX_CONTENT
    },
    Case {
        name: "13 conteúdo válido, sem documentos",
        build: full_content,
        ..BUILD
    },
    Case {
        name: "13 conteúdo leve, sem documentos",
        build: light_content,
        ..BUILD
    },
    Case {
        name: "13 finalização leve sem um dos documentos",
        build: |p| {
            built(p, light_content);
            remove(p, DOCUMENTS[1]);
        },
        ..BUILD
    },
    Case {
        name: "13 conteúdo editado depois do build",
        build: |p| {
            built(p, full_content);
            date_document(p, DOCUMENTS[1], Duration::from_secs(1));
        },
        ..BUILD
    },
    Case {
        name: "13 documento desatualizado, com o destino ocupado",
        build: |p| {
            built(p, light_content);
            occupy(p);
            date_document(p, DOCUMENTS[1], Duration::from_secs(1));
        },
        ..BUILD
    },
    Case {
        name: "14 destino do arquivamento ocupado",
        build: |p| {
            built(p, light_content);
            occupy(p);
        },
        missing: &["o destino dos documentos já existe: docs/specs/SPEC-001"],
        stop: Some("o destino do arquivamento já existe"),
        next: "perguntar ao usuário o que fazer com o que está em `Falta:` e, com o destino livre, rodar `vostok finalize archive SPEC-001`",
        code: 4,
        skill: Some("finalize-spec"),
        ..ARCHIVE
    },
    Case {
        name: "15 documentos atuais",
        build: |p| built(p, full_content),
        ..ARCHIVE
    },
    Case {
        name: "15 documentos atuais da finalização leve",
        build: |p| built(p, light_content),
        ..ARCHIVE
    },
    Case {
        name: "15 documentos com a mesma data do conteúdo",
        build: |p| {
            built(p, light_content);
            for document in DOCUMENTS {
                date_document(p, document, Duration::ZERO);
            }
        },
        ..ARCHIVE
    },
    Case {
        name: "17 arquivada",
        build: |p| {
            built(p, light_content);
            finalize(p, "archive");
        },
        status: "archived",
        next: "nada a fazer",
        ..RUN
    },
    Case {
        name: "17 cancelada",
        build: |p| {
            drafted(p);
            passes(p, &["spec", "cancel", "SPEC-001", "--motivo", "desistência"]);
        },
        status: "cancelled",
        next: "nada a fazer",
        ..RUN
    },
];
