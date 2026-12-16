import { describe, expect, it } from 'vitest';
import { barState, type BarNotice } from './settings-bar-state';
import { SETTINGS_FIXTURE } from './settings-fixture';

const data = SETTINGS_FIXTURE;
const base = { data, draft: {}, errors: {}, saving: false, notice: null as BarNotice | null };
const changed = { 'main.panel_port': 4000 };
const refused = (extra: Partial<Extract<BarNotice, { kind: 'refused' }>> = {}): BarNotice => ({ kind: 'refused', text: 'Falhou.', conflict: false, fields: false, ...extra });

describe('estado da barra de salvar', () => {
  it('sem mudanças: Nenhuma mudança com os dois botões desligados', () => {
    expect(barState(base)).toEqual({ kind: 'idle', discard: false, save: false });
  });

  it('com mudanças: contagem, categorias e estruturais, com Descartar ligado e Salvar primário', () => {
    const state = barState({ ...base, draft: { ...changed, 'tasks.change_subsection': 'X' } });
    expect(state).toEqual({ kind: 'changes', count: 2, categories: ['Painel e projeto', 'Pastas e formato'], structural: 1, discard: true, save: true });
  });

  it('erro de validação: contagem de campos e Ir ao campo, com Salvar desligado', () => {
    const state = barState({ ...base, draft: changed, errors: { 'main.panel_port': 'Inválido' } });
    expect(state).toEqual({ kind: 'invalid', fields: 1, discard: true, save: false });
  });

  it('salvando: Salvando N mudanças com os dois botões desligados', () => {
    const state = barState({ ...base, draft: changed, saving: true });
    expect(state).toEqual({ kind: 'saving', count: 1, discard: false, save: false });
  });

  it('salvo: arquivos gravados com os dois botões desligados', () => {
    const state = barState({ ...base, notice: { kind: 'saved', files: ['main.yml', 'autonomy.yml'] } });
    expect(state).toEqual({ kind: 'saved', files: ['main.yml', 'autonomy.yml'], discard: false, save: false });
  });

  it('recusa do servidor: a mensagem com os dois botões ligados', () => {
    const state = barState({ ...base, draft: changed, notice: refused({ conflict: true, text: 'O arquivo main.yml mudou fora do painel.' }) });
    expect(state).toEqual({ kind: 'refused', text: 'O arquivo main.yml mudou fora do painel.', conflict: true, canJump: false, discard: true, save: true });
  });

  it('a recusa 422 sem texto diz quantos campos o servidor recusou', () => {
    const one = barState({ ...base, draft: changed, errors: { 'main.panel_port': 'x' }, notice: refused({ text: '', fields: true }) });
    expect(one).toMatchObject({ kind: 'refused', text: 'O servidor recusou 1 campo. Corrija e salve de novo.', canJump: true });
    const two = barState({ ...base, draft: changed, errors: { a: 'x', b: 'y' }, notice: refused({ text: '', fields: true }) });
    expect(two).toMatchObject({ text: 'O servidor recusou 2 campos. Corrija e salve de novo.', canJump: true });
  });

  it('a prioridade é salvando, recusa, erro, salvo, mudanças e nada', () => {
    const all = { ...base, draft: changed, errors: { x: 'e' } };
    expect(barState({ ...all, saving: true, notice: refused() }).kind).toBe('saving');
    expect(barState({ ...all, notice: refused() }).kind).toBe('refused');
    expect(barState(all).kind).toBe('invalid');
    expect(barState({ ...base, draft: changed, notice: { kind: 'saved', files: ['main.yml'] } }).kind).toBe('saved');
    expect(barState({ ...base, draft: changed }).kind).toBe('changes');
    expect(barState(base).kind).toBe('idle');
  });
});
