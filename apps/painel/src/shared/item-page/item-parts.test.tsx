import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ChildRows } from './child-rows';
import { ItemHeader } from './item-header';
import { ItemStateBand, type ItemState } from './item-state-band';
import { leadOf } from './item-text';

afterEach(() => { cleanup(); vi.restoreAllMocks(); history.replaceState(null, '', '/'); });

const state = (over: Partial<ItemState> = {}): ItemState => ({
  progress: { done: 2, total: 3, unit: 'tarefas' },
  status: 'Planejada',
  nextLabel: 'Próximo passo',
  next: 'TASK-03 · pendente',
  aval: 'aval até implemented',
  avalOn: true,
  blocked: false,
  pendency: '',
  wait: null,
  ...over,
});

describe('ItemHeader', () => {
  it('traz tipo, ID, selo, título e descrição', () => {
    render(<ItemHeader level="spec" id="SPEC-001" status="planned" title="Título" lead="Descrição."><i>depois</i></ItemHeader>);
    expect(screen.getByText('Spec')).toBeTruthy();
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    expect(screen.getByText('planejada')).toBeTruthy();
    expect(screen.getByRole('heading', { level: 1, name: 'Título' })).toBeTruthy();
    const lead = screen.getByText('Descrição.');
    expect(lead.nextElementSibling?.textContent).toBe('depois');
  });

  it('sem descrição não mostra parágrafo', () => {
    const { container } = render(<ItemHeader level="task" id="TASK-01" status="done" title="T" />);
    expect(container.querySelector('p')).toBeNull();
  });
});

describe('ItemStateBand', () => {
  it('mostra estado, próximo passo e a pendência', () => {
    render(<ItemStateBand state={state()} onReveal={() => undefined} />);
    const band = screen.getByRole('region', { name: 'O essencial' });
    for (const text of ['Estado', '2 de 3', 'tarefas', 'Próximo passo', 'TASK-03 · pendente', 'aval até implemented', 'Pendência']) {
      expect(band.textContent).toContain(text);
    }
  });

  it('a faixa mostra a porcentagem concluída, sem chegar a 100% antes do fim', () => {
    const percentOf = (done: number, total: number) => {
      cleanup();
      render(<ItemStateBand state={state({ progress: { done, total, unit: 'tarefas' } })} onReveal={() => undefined} />);
      return screen.getByRole('region', { name: 'O essencial' }).textContent?.match(/\d+%/)?.[0];
    };
    expect(percentOf(44, 55)).toBe('80%');
    expect(screen.getByRole('region', { name: 'O essencial' }).textContent).toContain('80% · Planejada');
    expect(percentOf(199, 200)).toBe('99%');
    expect(percentOf(3, 3)).toBe('100%');
    expect(percentOf(0, 2)).toBe('0%');
    expect(percentOf(0, 0)).toBeUndefined();
  });

  it('sem pendência a faixa diz Sem pendência', () => {
    render(<ItemStateBand state={state()} onReveal={() => undefined} />);
    expect(screen.getByText('Sem pendência')).toBeTruthy();
  });

  it('a Pendência traz o texto, as frases e o botão de copiar a frase', () => {
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(<ItemStateBand state={state({ pendency: 'aguarda o agente', pendencyNotes: ['Evidências conferidas. A finalização começa com “conferi” no chat.'], copy: 'conferi' })} onReveal={() => undefined} />);
    const band = screen.getByRole('region', { name: 'O essencial' });
    expect(band.textContent).toContain('aguarda o agente');
    expect(band.textContent).toContain('Evidências conferidas. A finalização começa com “conferi” no chat.');
    fireEvent.click(screen.getByRole('button', { name: 'Copiar a frase “conferi”' }));
    expect(writeText).toHaveBeenCalledWith('conferi');
  });

  it('só a célula Pendência tem botão', () => {
    render(<ItemStateBand state={state({ pendency: '1 a conferir', wait: { label: 'Conferir 1 evidência', section: 'evidencias' } })} onReveal={() => undefined} />);
    expect(screen.getByText('Estado').closest('div')?.querySelector('button')).toBeNull();
    expect(screen.getByText('Próximo passo').closest('div')?.querySelector('button')).toBeNull();
    expect(screen.getByText('Pendência').closest('div')?.querySelector('button')?.textContent).toContain('Conferir 1 evidência');
  });

  it('a ação de seção chama onReveal', () => {
    const onReveal = vi.fn();
    render(<ItemStateBand state={state({ wait: { label: 'Conferir 2 evidências', section: 'evidencias' } })} onReveal={onReveal} />);
    fireEvent.click(screen.getByRole('button', { name: 'Conferir 2 evidências' }));
    expect(onReveal).toHaveBeenCalledWith('evidencias');
  });

  it('a ação com endereço navega', () => {
    vi.spyOn(window.history, 'pushState');
    render(<ItemStateBand state={state({ wait: { label: 'Conferir', href: '/tarefas/SPEC-001/TASK-02#evidencias' } })} onReveal={() => undefined} />);
    fireEvent.click(screen.getByRole('button', { name: 'Conferir' }));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-02');
  });

  it('com Abrir e Conferir, o Abrir é vermelho, o Conferir é roxo e os dois têm ícone e a mesma largura', () => {
    render(<ItemStateBand state={state({ pendency: '1 bloqueada', open: { label: 'Abrir TASK-02', href: '/tarefas/SPEC-001/TASK-02' }, wait: { label: 'Conferir 3 evidências', href: '/conferir?spec=SPEC-001' } })} onReveal={() => undefined} />);
    const buttons = within(screen.getByText('Pendência').closest('div') as HTMLElement).getAllByRole('button');
    expect(buttons.map((button) => button.textContent)).toEqual(['Abrir TASK-02', 'Conferir 3 evidências']);
    expect(buttons[0].className).toMatch(/danger/);
    expect(buttons[1].className).toMatch(/primary/);
    expect(buttons.map((button) => button.querySelectorAll('[data-button-icon] svg').length)).toEqual([1, 1]);
    expect(buttons[0].parentElement?.className).toMatch(/pair/);
    expect(buttons[0].parentElement).toBe(buttons[1].parentElement);
  });

  it('o Abrir navega para a tarefa e o Conferir para a conferência', () => {
    render(<ItemStateBand state={state({ open: { label: 'Abrir TASK-02', href: '/tarefas/SPEC-001/TASK-02' }, wait: { label: 'Conferir 3 evidências', href: '/conferir?spec=SPEC-001' } })} onReveal={() => undefined} />);
    fireEvent.click(screen.getByRole('button', { name: 'Abrir TASK-02' }));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-02');
    fireEvent.click(screen.getByRole('button', { name: 'Conferir 3 evidências' }));
    expect(window.location.pathname).toBe('/conferir');
  });

  it('sem Abrir, o Conferir continua sendo o botão principal', () => {
    render(<ItemStateBand state={state({ wait: { label: 'Conferir 2 evidências', section: 'evidencias' } })} onReveal={() => undefined} />);
    expect(screen.getByRole('button', { name: 'Conferir 2 evidências' }).className).toMatch(/primary/);
  });

  it('só o Abrir, sem evidências a conferir, é o único botão e não mostra "Sem pendência"', () => {
    render(<ItemStateBand state={state({ pendency: '1 bloqueada', open: { label: 'Abrir TASK-02', href: '/tarefas/SPEC-001/TASK-02' } })} onReveal={() => undefined} />);
    expect(screen.getAllByRole('button').map((button) => button.textContent)).toEqual(['Abrir TASK-02']);
    expect(screen.queryByText('Sem pendência')).toBeNull();
  });
});

describe('ChildRows', () => {
  it('mostra chip, título, ID, detalhe, selo e anel', () => {
    const { container } = render(
      <ChildRows
        label="Filhos"
        rows={[
          { level: 'spec', id: 'SPEC-101', title: 'Catálogo', href: '/specs/SPEC-101', detail: '1 de 2', status: 'planned', progress: { done: 1, total: 2 } },
          { level: 'task', id: 'TASK-01', title: 'Tela', href: '/tarefas/S/TASK-01', detail: '', status: 'pending' },
        ]}
      />,
    );
    const list = screen.getByRole('list', { name: 'Filhos' });
    const first = list.querySelectorAll('a')[0];
    expect(first.getAttribute('href')).toBe('/specs/SPEC-101');
    expect(first.textContent).toContain('SPEC-101 · 1 de 2');
    expect(first.textContent).toContain('planejada');
    expect(container.querySelectorAll('[title="1 de 2 concluídas"]').length).toBe(1);
    expect(container.querySelectorAll('[title$="concluídas"]').length).toBe(1);
  });
});

describe('item-text', () => {
  it('leadOf pega o primeiro parágrafo', () => {
    const md = '---\nid: X\n---\n# Título\n\n- lista\n\n| a | b |\n\nPrimeira `linha`\ncom **junção**.\n\nOutro.';
    expect(leadOf(md)).toBe('Primeira linha com junção.');
    expect(leadOf('# T\n\n## Objetivo\n\nAlvo da spec.\n\n## Escopo\n\nOutro.', 'Objetivo')).toBe('Alvo da spec.');
    expect(leadOf('# T\n\n- só lista')).toBe('');
  });

  it('leadOf sem a seção pedida devolve vazio', () => {
    expect(leadOf('# T\n\nTexto solto.', 'Objetivo')).toBe('');
    expect(leadOf('# T\n\n## Escopo\n\nOutro.', 'Objetivo')).toBe('');
  });
});
