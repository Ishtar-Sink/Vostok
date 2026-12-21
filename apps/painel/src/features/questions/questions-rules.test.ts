import { describe, expect, it } from 'vitest';
import { answered, documentOf, question, reply } from './questions-test-data';
import { allQuestions, canConclude, countByKind, kindOf, matchesFilter, savedLabel, unresolved } from './questions-rules';

const withOther = () => question({ id: 'Q-05', estado: 'respondida', vigente: reply('outro', { texto: 'Aviso na linha' }) });

describe('kindOf', () => {
  it('kindOf separa recomendada, outra opção e outro', () => {
    expect(kindOf(answered('Q-01', 'A'))).toBe('recomendada');
    expect(kindOf(answered('Q-02', 'B'))).toBe('outra');
    expect(kindOf(withOther())).toBe('outro');
  });

  it('kindOf devolve o estado da API em pendente, bloqueada, não se aplica e rever', () => {
    expect(kindOf(question({ estado: 'pendente' }))).toBe('pendente');
    expect(kindOf(question({ estado: 'bloqueada' }))).toBe('bloqueada');
    expect(kindOf(question({ estado: 'nao_se_aplica' }))).toBe('nao_se_aplica');
    expect(kindOf(question({ estado: 'rever', vigente: reply('A') }))).toBe('rever');
  });
});

const mixed = () => [
  answered('Q-01', 'A'),
  answered('Q-02', 'B'),
  withOther(),
  question({ id: 'Q-04', estado: 'pendente' }),
  question({ id: 'Q-06', estado: 'bloqueada' }),
  question({ id: 'Q-07', estado: 'nao_se_aplica' }),
  question({ id: 'Q-08', estado: 'rever', vigente: reply('A') }),
];

describe('regras da revisão', () => {
  it('countByKind conta as sete situações, herdadas incluídas', () => {
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', estado: 'pendente' });
    expect(countByKind([...mixed(), inherited])).toEqual({
      recomendada: 1,
      outra: 1,
      outro: 1,
      pendente: 2,
      bloqueada: 1,
      nao_se_aplica: 1,
      rever: 1,
    });
  });

  it('unresolved lista pendente e rever, próprias e herdadas', () => {
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', estado: 'pendente' });
    expect(unresolved([...mixed(), inherited]).map((item) => item.id)).toEqual(['Q-04', 'Q-08', 'PRJ-001/Q-01']);
  });

  it('canConclude não deixa concluir com pendente ou rever', () => {
    expect(canConclude([answered('Q-01', 'A'), question({ id: 'Q-02', estado: 'pendente' })])).toBe(false);
    expect(canConclude([answered('Q-01', 'A'), question({ id: 'Q-02', estado: 'rever', vigente: reply('A') })])).toBe(false);
  });

  it('canConclude não trata a bloqueada como pendência por si', () => {
    expect(canConclude([answered('Q-01', 'A'), question({ id: 'Q-02', estado: 'bloqueada' })])).toBe(true);
  });

  it('canConclude conclui quando tudo está respondido ou não se aplica', () => {
    expect(canConclude([answered('Q-01', 'A'), question({ id: 'Q-02', estado: 'nao_se_aplica' })])).toBe(true);
  });

  it('allQuestions junta as próprias e as herdadas, nessa ordem', () => {
    const doc = documentOf([answered('Q-01', 'A')], [question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001' })]);
    expect(allQuestions(doc).map((item) => item.id)).toEqual(['Q-01', 'PRJ-001/Q-01']);
  });
});

describe('matchesFilter', () => {
  const ids = (filter: Parameters<typeof matchesFilter>[0]) => mixed().filter((item) => matchesFilter(filter, item)).map((item) => item.id);

  it('matchesFilter pendentes pega pendente, bloqueada e rever', () => {
    expect(ids('pendentes')).toEqual(['Q-04', 'Q-06', 'Q-08']);
  });

  it('matchesFilter respondidas pega recomendada, outra e outro', () => {
    expect(ids('respondidas')).toEqual(['Q-01', 'Q-02', 'Q-05']);
  });

  it('matchesFilter comentário pega só a resposta com comentário não vazio', () => {
    const list = [
      answered('Q-01', 'A', { vigente: reply('A', { comentario: 'Prefiro assim' }) }),
      answered('Q-02', 'A', { vigente: reply('A', { comentario: '   ' }) }),
      answered('Q-03', 'A'),
    ];
    expect(list.filter((item) => matchesFilter('comentario', item)).map((item) => item.id)).toEqual(['Q-01']);
  });

  it('matchesFilter todas pega tudo', () => {
    expect(ids('todas')).toHaveLength(7);
  });
});

describe('savedLabel', () => {
  it('savedLabel mostra a hora local e a origem', () => {
    expect(savedLabel(reply('A', { origem: 'painel' }))).toBe('Salvo às 19:30 · painel');
    expect(savedLabel(reply('A', { origem: 'chat' })).endsWith('· chat')).toBe(true);
  });
});
