//! Testes dos blocos que o `task advance` repassa da saída do filho.

use super::*;
use crate::commands::loops::{render_block, Loop, Signal, Target};

#[test]
fn blocks_of_takes_the_loops_block() {
    let volta = Loop {
        number: 1,
        date: "2026-12-27T10:00:00Z".into(),
        signal: Signal::TaskAdjustments,
        target: Target::Task("TASK-01".into()),
        signature: "abc".into(),
        count: 12,
        limit: 4,
        brake: true,
        detail: "ajustes".into(),
    };
    let block = render_block(&[volta], false);
    assert_eq!(block.lines().count(), 4, "{block}");
    let stdout = format!("Testes: ok\n{block}Próximo: x\n");
    assert_eq!(blocks_of(&stdout), [block.trim_end()]);
}

#[test]
fn blocks_of_takes_the_build_space_block() {
    let block = "## Espaço de build\n\n| Pasta | Tamanho |\n|---|---|\n| app/target | 3.0 GB |\n\nTotal: 3.0 GB de 0 GB. Sugestão: vostok build clean --maiores\nPara não limpar automaticamente, peça uma regra do projeto (skill adjust-rules).";
    let stdout = format!("Tarefa TASK-01 concluída: status 'done'.\n\n{block}\nTarefas de SPEC-001 ainda não concluídas: TASK-02\n");
    assert_eq!(blocks_of(&stdout), [block]);
}

#[test]
fn blocks_of_without_a_title_is_empty() {
    let stdout = "Testes: ok\n- item solto\nFreio: solto\n";
    assert_eq!(blocks_of(stdout), Vec::<String>::new());
}
