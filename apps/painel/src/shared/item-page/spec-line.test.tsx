import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { SpecLine } from './spec-line';

afterEach(() => { cleanup(); history.replaceState(null, '', '/'); });

describe('SpecLine', () => {
  it('mostra a spec com link e o título', () => {
    render(<SpecLine spec="SPEC-001" title="Catálogo" />);
    const link = screen.getByRole('link', { name: 'SPEC-001' });
    expect(link.getAttribute('href')).toBe('/specs/SPEC-001');
    expect(link.parentElement?.textContent).toBe('Spec SPEC-001 · Catálogo');
  });

  it('sem título mostra só a spec', () => {
    render(<SpecLine spec="SPEC-001" />);
    expect(screen.getByRole('link', { name: 'SPEC-001' }).parentElement?.textContent).toBe('Spec SPEC-001');
  });

  it('o clique no link usa o roteador', () => {
    render(<SpecLine spec="SPEC-001" />);
    fireEvent.click(screen.getByRole('link', { name: 'SPEC-001' }));
    expect(window.location.pathname).toBe('/specs/SPEC-001');
  });
});
