import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { EvidenceReview } from '../../../shared/api';
import type { MachineVerdict } from '../../../shared/review-queue-api';
import { isUnseen, MachineVerdictBlock } from './machine-verdict';

afterEach(cleanup);

const FOUND = { campo: 'Trecho', texto: 'Spec cancelada', passou: true, linha: 4 };
const ABSENT = { campo: 'Falha', texto: 'Erro 500', passou: true, linha: null };

const verdict = (over: Partial<MachineVerdict> = {}): MachineVerdict => ({ resultado: 'passou', oraculo: 'estrutura', itens: [FOUND, ABSENT], ...over });

const rows = () => within(screen.getByRole('list', { name: 'O que a máquina comparou' })).getAllByRole('listitem');
const tonesOf = () => rows().map((row) => row.querySelector('[data-tone]')?.getAttribute('data-tone'));

describe('MachineVerdictBlock', () => {
  it('mostra cada texto do Trecho e da Falha com o resultado escrito', () => {
    render(<MachineVerdictBlock verdict={verdict()} />);
    expect(screen.getByRole('heading', { level: 3, name: 'O que a máquina comparou' })).toBeTruthy();
    expect(rows().map((row) => row.textContent)).toEqual(['Spec cancelada Trecho: apareceu na linha 4', 'Erro 500 Falha: não apareceu']);
    expect(tonesOf()).toEqual(['good', 'good']);
    expect(screen.getByText('Textos procurados no texto da tela gravado junto do print.')).toBeTruthy();
  });

  it('veredicto reprovado avisa e diz o que não apareceu e a linha da Falha', () => {
    const items = [{ ...FOUND, passou: false, linha: null }, { ...ABSENT, passou: false, linha: 9 }];
    render(<MachineVerdictBlock verdict={verdict({ resultado: 'reprovou', itens: items })} />);
    expect(screen.getByText('Refeita, a comparação reprovou este print: confira com atenção antes de aceitar.')).toBeTruthy();
    expect(rows().map((row) => row.textContent)).toEqual(['Spec cancelada Trecho: não apareceu', 'Erro 500 Falha: apareceu na linha 9']);
    expect(tonesOf()).toEqual(['bad', 'bad']);
  });

  it('sem veredicto avisa que a conferência é só pela imagem', () => {
    render(<MachineVerdictBlock verdict={null} />);
    expect(screen.getByText('A evidência mudou depois da conferência da máquina, ou o registro dela não está disponível: confira pela imagem.')).toBeTruthy();
    expect(screen.queryByRole('list')).toBeNull();
  });

  it('veredicto humano avisa que a máquina não decidiu', () => {
    render(<MachineVerdictBlock verdict={verdict({ resultado: 'humano' })} />);
    expect(screen.getByText('A máquina não decidiu esta evidência: confira pela imagem.')).toBeTruthy();
    expect(screen.queryByRole('list')).toBeNull();
  });

  it('veredicto sem itens diz que não há textos comparados', () => {
    render(<MachineVerdictBlock verdict={verdict({ itens: [] })} />);
    expect(screen.getByText('A máquina não registrou textos comparados.')).toBeTruthy();
    expect(screen.queryByRole('list')).toBeNull();
  });
});

describe('isUnseen', () => {
  it('isUnseen aceita a conferida pela máquina e a trocada, e recusa a decidida pelo usuário', () => {
    const review = (status: EvidenceReview['status'], origin: string): EvidenceReview => ({ name: 'tela.png', kind: 'print', status, reason: '', origin });
    expect(isUnseen(review('conferida', 'oraculo'))).toBe(true);
    expect(isUnseen(review('a conferir', ''))).toBe(true);
    expect(isUnseen(review('conferida', 'painel'))).toBe(false);
    expect(isUnseen(review('recusada', 'painel'))).toBe(false);
    expect(isUnseen(undefined)).toBe(false);
  });

  it('isUnseen aceita a recusada só em tarefa concluída', () => {
    const refused: EvidenceReview = { name: 'tela.png', kind: 'print', status: 'recusada', reason: 'cor errada', origin: 'chat' };
    expect(isUnseen(refused, 'done')).toBe(true);
    expect(isUnseen(refused, 'in_progress')).toBe(false);
    expect(isUnseen(refused)).toBe(false);
  });
});
