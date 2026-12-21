import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { ReviewFrame, type ReviewFrameProps } from './review-frame';

afterEach(cleanup);

function frame(labels?: ReviewFrameProps['labels']) {
  return (
    <ReviewFrame
      title="Quadro"
      side={<p>lado</p>}
      main={<p>centro</p>}
      footer={<p>pé</p>}
      pane="main"
      onPaneChange={() => undefined}
      onClose={() => undefined}
      labels={labels}
    />
  );
}

describe('ReviewFrame labels', () => {
  it('sem labels o quadro usa Explicação, Evidência e Fechar (Esc)', () => {
    render(frame());
    expect(screen.getByRole('region', { name: 'Explicação' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Evidência' })).toBeTruthy();
    expect(screen.getByRole('tablist', { name: 'Partes da conferência' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Fechar (Esc)' })).toBeTruthy();
  });

  it('com labels os painéis, as abas e o fechar usam os nomes novos', () => {
    render(frame({ tabs: 'Partes', side: 'Perguntas', main: 'Pergunta', close: 'Sair' }));
    expect(screen.getByRole('region', { name: 'Perguntas' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Pergunta' })).toBeTruthy();
    expect(screen.getByRole('tablist', { name: 'Partes' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Sair' })).toBeTruthy();
  });
});
