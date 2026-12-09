import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { ProgressBar } from './progress-bar';

afterEach(cleanup);

describe('ProgressBar', () => {
  it('expõe o valor limitado a max', () => {
    const { rerender } = render(<ProgressBar label="Progresso" value={150} max={100} />);
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('100');
    rerender(<ProgressBar label="Progresso" value={-5} max={100} />);
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('0');
  });

  it('valueText vira aria-valuetext e texto visível', () => {
    render(<ProgressBar label="Progresso" value={4} max={9} valueText="4 de 9" />);
    expect(screen.getByRole('progressbar').getAttribute('aria-valuetext')).toBe('4 de 9');
    expect(screen.getByText('4 de 9').getAttribute('aria-hidden')).toBe('true');
  });

  it('indeterminado não anuncia valor', () => {
    render(<ProgressBar label="Progresso" value={0} indeterminate />);
    const barra = screen.getByRole('progressbar');
    expect(barra.getAttribute('aria-valuenow')).toBeNull();
    expect(barra.getAttribute('aria-busy')).toBe('true');
  });

  it('tone success e size compact usam as classes', () => {
    render(<ProgressBar label="Progresso" value={1} tone="success" size="compact" />);
    const barra = screen.getByRole('progressbar');
    expect(barra.className).toMatch(/success/);
    expect(barra.className).toMatch(/compact/);
  });

  it('a largura do preenchimento é a porcentagem', () => {
    render(<ProgressBar label="Progresso" value={25} max={50} />);
    const preenchimento = screen.getByRole('progressbar').firstElementChild as HTMLElement;
    expect(preenchimento.style.width).toBe('50%');
  });

  it('className e atributos vão para a barra', () => {
    render(<ProgressBar label="Progresso" value={1} className="extra" data-x="1" />);
    const barra = screen.getByRole('progressbar');
    expect(barra.className).toMatch(/extra/);
    expect(barra.getAttribute('data-x')).toBe('1');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <ProgressBar label="Progresso" value={4} max={9} valueText="4 de 9" />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
