import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { StatusBadge } from './status-badge';
import badgeCss from './status-badge.module.css?raw';

afterEach(cleanup);

describe('StatusBadge', () => {
  it('mostra o ícone e o rótulo do mapa do painel', () => {
    const { container } = render(<StatusBadge status="in_progress" />);
    expect(container.textContent).toBe('em execução');
    expect(container.querySelector('svg')).toBeTruthy();
  });

  it('usa o rótulo e o tom dados', () => {
    const { container } = render(<StatusBadge status="clear" label="clareado" tone="info" />);
    expect(container.textContent).toBe('clareado');
  });

  it('com archived acrescenta o selo Arquivada', () => {
    const { container } = render(<StatusBadge status="implemented" archived />);
    expect(container.textContent).toBe('implementadaArquivada');
  });

  it('sem archived não mostra o selo Arquivada', () => {
    const { container } = render(<StatusBadge status="implemented" />);
    expect(container.textContent).toBe('implementada');
  });

  it('CT-13: a spec archived mostra um só selo', () => {
    const { container } = render(<StatusBadge status="archived" archived />);
    expect(container.textContent).toBe('arquivada');
  });

  it('CT-13: a spec cancelled arquivada mantém os dois selos', () => {
    const { container } = render(<StatusBadge status="cancelled" archived />);
    expect(container.textContent).toBe('canceladaArquivada');
  });

  it('status desconhecido usa o ícone de informação e o rótulo do mapa', () => {
    const { container } = render(<StatusBadge status="outro_status" />);
    expect(container.textContent).toBe('outro status');
    expect(container.querySelector('svg')).toBeTruthy();
  });

  it('RF-01: o selo do projeto em andamento usa o ícone de play', () => {
    const { container } = render(<StatusBadge status="project_running" label="em andamento" tone="info" />);
    expect(container.textContent).toBe('em andamento');
    expect(container.querySelector('svg.lucide-play')).toBeTruthy();
  });

  it('RF-02: o selo do projeto pausado usa o ícone de pausa', () => {
    const { container } = render(<StatusBadge status="project_paused" label="pausado" tone="warning" />);
    expect(container.textContent).toBe('pausado');
    expect(container.querySelector('svg.lucide-pause')).toBeTruthy();
  });

  it('o rótulo não quebra em duas linhas dentro da célula da tabela', () => {
    const label = /\.label\s*\{([^}]*)\}/.exec(badgeCss);
    expect(label?.[1]).toContain('white-space: nowrap');
  });
});
