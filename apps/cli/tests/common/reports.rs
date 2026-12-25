//! Relato e sugestão válidos no check, usados pelos testes de relato e de publicação (SPEC-114).

pub const REPORT: &str = "---\nissue: null\ntitle: \"[harness-bug] x\"\ncreated_at: 2026-10-17T10:00:00Z\n---\n\n## Versão\n\nvostok 0.1.2, Linux\n\n## Comportamento atual\n\nA tarefa bloqueia.\n\n## Comportamento esperado\n\nA tarefa segue.\n\n## Como reproduzir\n\n1. Rode o comando.\n\n## Causa provável\n\nDesconhecida.\n\n## O que já foi tentado\n\nNada.\n";

pub const SUGGESTION: &str = "---\ntype: improvement\nissue: null\ntitle: \"[harness-improvement] y\"\ncreated_at: 2026-10-17T10:00:00Z\n---\n\n## Versão\n\nvostok 0.1.5, Linux\n\n## Situação atual\n\nAlgo.\n\n## Melhoria proposta\n\nOutro.\n\n## Benefício\n\nTempo.\n\n## Alternativas consideradas\n\nNenhuma.\n";
