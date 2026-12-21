import { describe, expect, it } from 'vitest';
import { answered, documentOf, question, reply } from './questions-test-data';
import { firstOpen, groupsOf, neighbor, orderOf, questionHref, specsOf } from './questions-order';

const inherited = (id: string, overrides = {}) => question({ id: `PRJ-001/${id}`, escopo: 'PRJ-001', ...overrides });

describe('groupsOf', () => {
  it('groupsOf agrupa as próprias por spec e as herdadas por projeto', () => {
    const doc = documentOf(
      [question({ id: 'Q-01' }), question({ id: 'Q-02', specs: ['SPEC-105', 'SPEC-110'] }), question({ id: 'Q-03' })],
      [inherited('Q-01')],
    );
    const groups = groupsOf(doc);
    expect(groups.map((group) => group.label)).toEqual(['SPEC-001', 'SPEC-105, SPEC-110', 'Herdadas de PRJ-001']);
    expect(groups.map((group) => group.items.map((item) => item.id))).toEqual([['Q-01', 'Q-03'], ['Q-02'], ['PRJ-001/Q-01']]);
  });

  it('groupsOf com filtro tira o grupo que ficar vazio', () => {
    const doc = documentOf([answered('Q-01', 'A'), question({ id: 'Q-02', specs: ['SPEC-105'] })], [inherited('Q-01', { estado: 'respondida', vigente: reply('A') })]);
    expect(groupsOf(doc, 'pendentes').map((group) => group.label)).toEqual(['SPEC-105']);
  });
});

describe('navegação', () => {
  const doc = documentOf([question({ id: 'Q-01' }), question({ id: 'Q-02', specs: ['SPEC-105'] }), question({ id: 'Q-03' })], [inherited('Q-01')]);

  it('orderOf segue a ordem dos grupos', () => {
    expect(orderOf(doc).map((item) => item.id)).toEqual(['Q-01', 'Q-03', 'Q-02', 'PRJ-001/Q-01']);
  });

  it('neighbor devolve a vizinha e null nas pontas', () => {
    const order = orderOf(doc);
    expect(neighbor(order, 'Q-03', 1)?.id).toBe('Q-02');
    expect(neighbor(order, 'Q-03', -1)?.id).toBe('Q-01');
    expect(neighbor(order, 'Q-01', -1)).toBeNull();
    expect(neighbor(order, 'PRJ-001/Q-01', 1)).toBeNull();
  });

  it('firstOpen escolhe a primeira pendente, depois a primeira em rever, depois a primeira', () => {
    const rever = question({ id: 'Q-02', estado: 'rever', vigente: reply('A') });
    expect(firstOpen([answered('Q-01', 'A'), rever, question({ id: 'Q-03' })])?.id).toBe('Q-03');
    expect(firstOpen([answered('Q-01', 'A'), rever])?.id).toBe('Q-02');
    expect(firstOpen([answered('Q-01', 'A'), answered('Q-02', 'B')])?.id).toBe('Q-01');
  });
});

describe('specsOf', () => {
  it('specsOf junta as specs das perguntas ou o escopo da spec', () => {
    expect(specsOf(documentOf([question()]))).toEqual(['SPEC-001']);
    const project = documentOf(
      [question({ specs: ['SPEC-002', 'SPEC-001'] }), question({ id: 'Q-02', specs: ['SPEC-001', 'SPEC-003'] })],
      [],
      { escopo: 'PRJ-001' },
    );
    expect(specsOf(project)).toEqual(['SPEC-002', 'SPEC-001', 'SPEC-003']);
    const onlyInherited = documentOf([], [inherited('Q-01', { specs: ['SPEC-001', 'SPEC-002'] })]);
    expect(specsOf(onlyInherited)).toEqual(['SPEC-001']);
  });
});

describe('questionHref', () => {
  it('questionHref monta o endereço com a pergunta e codifica a herdada', () => {
    expect(questionHref('SPEC-001', 'Q-03')).toBe('/refinar/SPEC-001?pergunta=Q-03');
    expect(questionHref('SPEC-001')).toBe('/refinar/SPEC-001');
    expect(questionHref('SPEC-001', 'PRJ-001/Q-01')).toBe('/refinar/SPEC-001?pergunta=PRJ-001%2FQ-01');
  });
});
