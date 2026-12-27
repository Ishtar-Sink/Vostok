//! Um plano em cada situação da ordem de decisão, com a saída esperada do `plan next` (SPEC-113).
//! O número no nome é o da linha na ordem de decisão.

use super::detail_fixture::{fill_task, score, write_file};
use super::next_steps::{edit, Case};
use super::plan_fixture::*;

const NOTHING: Case = Case {
    name: "",
    build: |_| {},
    status: "approved",
    missing: &[],
    stop: None,
    next: "nada a fazer",
    skill: None,
    code: 0,
};
const SPEC_NEXT: Case = Case {
    next: "vostok spec next SPEC-001",
    ..NOTHING
};
const RECORD_SPEC: Case = Case {
    next: "vostok spec adjust record-manual SPEC-001",
    ..NOTHING
};
const NO_PLAN: Case = Case {
    stop: Some("a spec não tem plano de tarefas"),
    next: "criar o plano pela skill plan-tasks, com `vostok plan create SPEC-001`",
    skill: Some("plan-tasks"),
    code: 3,
    ..NOTHING
};
const OUTDATED: Case = Case {
    stop: Some("o plano foi feito para outra versão da spec"),
    ..NO_PLAN
};
const WAVE: Case = Case {
    status: "planned",
    next: "vostok task wave show SPEC-001",
    ..NOTHING
};
const SPEC_EDITED: Case = Case {
    status: "planned",
    stop: Some("a spec foi editada à mão depois da aprovação"),
    next: "registrar a edição pela skill adjust-spec, com `vostok spec adjust record SPEC-001 \"<resumo>\" --ids <IDs mudados>`",
    skill: Some("adjust-spec"),
    code: 3,
    ..NOTHING
};
const OUTDATED_EXTENSION: Case = Case {
    status: "planned",
    missing: &["RF-02 pede tarefa nova"],
    next: "criar o plano pela skill plan-tasks, com `vostok plan extend SPEC-001`",
    ..OUTDATED
};
const EXTEND: Case = Case {
    status: "planned",
    missing: &["RF-02 pede tarefa nova"],
    next: "vostok plan extend SPEC-001",
    ..NOTHING
};
const INCOMPLETE: Case = Case {
    stop: Some("o plano ainda não está completo"),
    next: "completar o plano pela skill plan-tasks e rodar `vostok plan score SPEC-001`",
    skill: Some("plan-tasks"),
    code: 3,
    ..NOTHING
};
const RECORD_PLAN: Case = Case {
    next: "vostok plan adjust record-manual SPEC-001",
    ..NOTHING
};
const INVALID: Case = Case {
    stop: Some("o plano tem problemas"),
    next: "corrigir o que está em `Falta:` pela skill adjust-plan",
    skill: Some("adjust-plan"),
    code: 3,
    ..NOTHING
};
const DETAIL: Case = Case {
    missing: &["TASK-01: a detalhar"],
    stop: Some("há tarefa a detalhar ou com problema"),
    next: "detalhar ou corrigir o que está em `Falta:` pela skill approve-plan, a partir de `vostok task detail ready SPEC-001`, e conferir com `vostok plan approve validate SPEC-001`",
    skill: Some("approve-plan"),
    code: 3,
    ..NOTHING
};
const MARK_PLANNED: Case = Case {
    next: "vostok plan approve mark-planned SPEC-001",
    ..NOTHING
};
const REVIEW: Case = Case {
    stop: Some("a versão atual do plano não tem revisão registrada"),
    next: "rodar `vostok review brief plan SPEC-001`, passar o roteiro ao revisor e gravar a resposta com `vostok review record plan SPEC-001`",
    code: 3,
    ..NOTHING
};
const APPROVAL: Case = Case {
    stop: Some("o plano espera a aprovação do usuário"),
    next: "mostrar ao usuário o plano e a versão de `vostok plan validate SPEC-001`, perguntar se aprova e, com o sim, rodar `vostok plan approve create-tasks SPEC-001 --version <versão mostrada ao usuário>`",
    skill: Some("approve-plan"),
    code: 4,
    ..NOTHING
};

pub const CASES: [Case; 38] = [
    Case {
        name: "01 arquivada",
        build: |p| archived(p, "archived"),
        status: "archived",
        ..NOTHING
    },
    Case {
        name: "01 cancelada",
        build: |p| archived(p, "cancelled"),
        status: "cancelled",
        ..NOTHING
    },
    Case {
        name: "01 no arquivo com o status antigo",
        build: |p| archived(p, "planned"),
        status: "planned",
        ..NOTHING
    },
    Case {
        name: "01 cancelada ainda na pasta de specs",
        build: |p| with_status(p, "cancelled"),
        status: "cancelled",
        ..NOTHING
    },
    Case {
        name: "02 em rascunho",
        build: |p| with_status(p, "draft"),
        status: "draft",
        ..SPEC_NEXT
    },
    Case {
        name: "02 refinada",
        build: |p| with_status(p, "refined"),
        status: "refined",
        ..SPEC_NEXT
    },
    Case {
        name: "03 implementada",
        build: |p| with_status(p, "implemented"),
        status: "implemented",
        ..SPEC_NEXT
    },
    Case {
        name: "04 aprovada e editada à mão, com o plano pronto",
        build: |p| {
            ready(p);
            edit_spec(p);
        },
        ..RECORD_SPEC
    },
    Case {
        name: "05 aprovada sem plano",
        build: without_plan,
        ..NO_PLAN
    },
    Case {
        name: "06 aprovada com o plano desatualizado",
        build: |p| {
            ready(p);
            outdate(p);
        },
        ..OUTDATED
    },
    Case {
        name: "07 planejada com tudo coberto",
        build: |p| planned(p, "done", ALL_IDS),
        ..WAVE
    },
    Case {
        name: "07 planejada em que a cancelada cobre",
        build: |p| planned(p, "cancelled", ALL_IDS),
        ..WAVE
    },
    Case {
        name: "07 planejada com o plano inicial que sobrou",
        build: |p| {
            detailed(p);
            set_spec_status(p, "planned");
        },
        ..WAVE
    },
    Case {
        name: "07 planejada, editada à mão e com o plano desatualizado sem ID a cobrir",
        build: |p| {
            detailed(p);
            set_spec_status(p, "planned");
            outdate(p);
            edit_spec(p);
        },
        ..WAVE
    },
    Case {
        name: "08 planejada e editada à mão, com ID a cobrir",
        build: |p| {
            planned(p, "done", FIRST_IDS);
            edit_spec(p);
        },
        ..SPEC_EDITED
    },
    Case {
        name: "08 planejada e editada à mão, com a extensão aberta e tudo coberto",
        build: |p| {
            extension_created(p);
            edit_spec(p);
        },
        ..SPEC_EDITED
    },
    Case {
        name: "10 planejada com ID a cobrir e a extensão desatualizada",
        build: |p| {
            extended(p);
            outdate(p);
        },
        ..OUTDATED_EXTENSION
    },
    Case {
        name: "11 planejada com ID a cobrir e sem plano",
        build: |p| planned(p, "done", FIRST_IDS),
        ..EXTEND
    },
    Case {
        name: "11 planejada com o ID de extend_ids já coberto",
        build: |p| {
            planned(p, "done", ALL_IDS);
            edit(
                p,
                SPEC,
                "updated_at: null",
                "updated_at: null\nextend_ids: [RF-02]",
            );
        },
        ..EXTEND
    },
    Case {
        name: "12 variável sem preencher, com o hash já diferente",
        build: |p| {
            ready(p);
            edit(p, PLAN, "Um plano.", "#{PLAN_OVERVIEW}");
        },
        missing: &["variável sem preencher: 12:#{PLAN_OVERVIEW}"],
        ..INCOMPLETE
    },
    Case {
        name: "12 preenchido e sem o plan score, com o hash já diferente",
        build: |p| {
            unscored(p);
            edit(p, PLAN, "Um plano.", "Outro plano.");
        },
        missing: &[
            "TASK-01: perfil \"-\" diferente do calculado \"padrao\" (execute vostok plan score)",
            "TASK-02: perfil \"-\" diferente do calculado \"mecanica\" (execute vostok plan score)",
        ],
        ..INCOMPLETE
    },
    Case {
        name: "12 extensão preenchida e sem o plan score",
        build: extended,
        status: "planned",
        missing: &[
            "TASK-02: perfil \"-\" diferente do calculado \"mecanica\" (execute vostok plan score)",
            "TASK-03: perfil \"-\" diferente do calculado \"mecanica\" (execute vostok plan score)",
            "TASK-02: onda \"-\" diferente da calculada \"2\" (execute vostok plan score)",
            "TASK-03: onda \"-\" diferente da calculada \"3\" (execute vostok plan score)",
            "TASK-02: arquivos a criar e a alterar diferentes dos calculados pelos componentes (execute vostok plan score)",
            "TASK-03: arquivos a criar e a alterar diferentes dos calculados pelos componentes (execute vostok plan score)",
        ],
        ..INCOMPLETE
    },
    Case {
        name: "13 plano editado à mão, já inválido",
        build: |p| {
            ready(p);
            edit_plan(p);
        },
        ..RECORD_PLAN
    },
    Case {
        name: "13 extensão editada à mão",
        build: |p| {
            extended(p);
            score(p);
            edit_plan(p);
        },
        status: "planned",
        ..RECORD_PLAN
    },
    Case {
        name: "14 plano inválido",
        build: |p| {
            ready(p);
            edit_plan(p);
            record_plan(p);
        },
        missing: &[
            "TASK-01: tipo inválido \"tarefas\" (use: tarefa historia bug )",
        ],
        ..INVALID
    },
    Case {
        name: "15 tarefas criadas, com a TASK-02 à espera da TASK-01",
        build: created,
        ..DETAIL
    },
    Case {
        name: "15 tarefas criadas, com a revisão ligada e sem registro",
        build: |p| {
            created(p);
            set_plan_review(p, "true");
        },
        ..DETAIL
    },
    Case {
        name: "15 tarefa com só o executivo.md por preencher",
        build: without_summary,
        ..DETAIL
    },
    Case {
        name: "15 tarefa a detalhar com outro problema",
        build: |p| {
            without_summary(p);
            edit(p, STATE, "covers: [RF-01", "covers: [RF-02");
        },
        missing: &[
            "TASK-01: a detalhar",
            "TASK-01: cobertura 'RF-02, CT-01' diferente da do plano 'RF-01, CT-01'",
        ],
        ..DETAIL
    },
    Case {
        name: "15 tarefa detalhada com problema e outra fora do plano",
        build: |p| {
            detailed(p);
            edit(p, STATE, "covers: [RF-01", "covers: [RF-02");
            write_file(
                p,
                "vostok/work/tasks/SPEC-001/TASK-09/estado.yml",
                "id: TASK-09\n",
            );
        },
        missing: &[
            "TASK-01: cobertura 'RF-02, CT-01' diferente da do plano 'RF-01, CT-01'",
            "TASK-09: tarefa que não existe no plano",
        ],
        ..DETAIL
    },
    Case {
        name: "15 extensão com tarefa a detalhar e outra à espera",
        build: extension_created,
        status: "planned",
        missing: &["TASK-02: a detalhar"],
        ..DETAIL
    },
    Case {
        name: "16 só resta a tarefa à espera da TASK-01",
        build: detailed,
        ..MARK_PLANNED
    },
    Case {
        name: "16 extensão em que só resta a tarefa à espera da TASK-02",
        build: |p| {
            extension_created(p);
            fill_task(p, "TASK-02", "RF-02");
        },
        status: "planned",
        ..MARK_PLANNED
    },
    Case {
        name: "17 revisão ligada sem registro",
        build: |p| {
            ready(p);
            set_plan_review(p, "true");
        },
        ..REVIEW
    },
    Case {
        name: "17 revisão registrada numa versão anterior do plano",
        build: |p| {
            reviewed(p);
            edit(p, PLAN, "Um plano.", "Outro plano.");
            record_plan(p);
        },
        ..REVIEW
    },
    Case {
        name: "18 plano pronto",
        build: ready,
        ..APPROVAL
    },
    Case {
        name: "18 plano pronto com a versão atual revisada",
        build: reviewed,
        ..APPROVAL
    },
    Case {
        name: "18 extensão pronta",
        build: |p| {
            extended(p);
            score(p);
        },
        status: "planned",
        ..APPROVAL
    },
];
