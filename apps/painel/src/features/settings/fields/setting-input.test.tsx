import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting, CatalogValue } from '../../../shared/api';
import { SettingInput } from './setting-input';

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function close() {
    this.removeAttribute('open');
  };
});
afterEach(cleanup);

const WEIGHTS = 'files_create: 2       # arquivos a criar\nfiles_change: 1       # arquivos a alterar';

function key(partial: Partial<CatalogSetting> & Pick<CatalogSetting, 'chave' | 'tipo' | 'rotulo' | 'valor'>): CatalogSetting {
  return { arquivo: `${partial.chave.split('.')[0]}.yml`, ajuda: '', categoria: 'Teste', nivel: 'essencial', subgrupo: null, estrutural: false, ...partial };
}

function Harness({ setting, error, onChange }: { setting: CatalogSetting; error?: string; onChange?: (valor: CatalogValue) => void }) {
  const [value, setValue] = useState<CatalogValue>(setting.valor);
  return <SettingInput setting={setting} value={value} error={error} onChange={(next) => { onChange?.(next); setValue(next); }} />;
}

describe('SettingInput', () => {
  it('número aceita digitação e passos', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'autonomy.max_decisions', tipo: 'numero', rotulo: 'Limite de decisões', valor: 0 })} />);
    const field = screen.getByRole('spinbutton', { name: 'Limite de decisões' }) as HTMLInputElement;
    fireEvent.input(field, { target: { value: '7' } });
    fireEvent.click(screen.getByRole('button', { name: 'Aumentar Limite de decisões' }));
    expect(field.value).toBe('8');
    expect(onChange).toHaveBeenLastCalledWith(8);
    fireEvent.input(field, { target: { value: '' } });
    expect(onChange).toHaveBeenLastCalledWith('');
  });

  it('sim ou não vira interruptor', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'main.review.task', tipo: 'booleano', rotulo: 'Revisar a tarefa', valor: true })} />);
    const toggle = screen.getByRole('switch', { name: 'Revisar a tarefa' });
    expect(toggle.getAttribute('aria-checked')).toBe('true');
    fireEvent.click(toggle);
    expect(onChange).toHaveBeenCalledWith(false);
  });

  it('opções de até três valores viram botões lado a lado e mais de três um select', () => {
    const onChange = vi.fn();
    const base = { chave: 'autonomy.evidence_review', tipo: 'opcoes' as const, rotulo: 'Quem confere', valor: 'usuario' };
    const { unmount } = render(<Harness onChange={onChange} setting={key({ ...base, opcoes: ['usuario', 'coordenador'] })} />);
    fireEvent.click(screen.getByRole('radio', { name: 'coordenador' }));
    expect(onChange).toHaveBeenCalledWith('coordenador');
    expect(screen.queryByRole('button', { name: /Quem confere/ })).toBeNull();
    unmount();
    render(<Harness setting={key({ ...base, opcoes: ['usuario', 'coordenador', 'a', 'b'] })} />);
    expect(screen.getByRole('button', { name: /Quem confere/ }).getAttribute('aria-haspopup')).toBe('listbox');
    expect(screen.queryAllByRole('radio')).toHaveLength(0);
  });

  it('o interruptor mostra Ligado ou Desligado ao lado e leva o nome da chave', () => {
    render(<Harness setting={key({ chave: 'main.review.task', tipo: 'booleano', rotulo: 'Revisar a tarefa', valor: true })} />);
    const toggle = screen.getByRole('switch', { name: 'Revisar a tarefa' });
    expect(screen.getByText('Ligado')).toBeTruthy();
    fireEvent.click(toggle);
    expect(screen.getByText('Desligado')).toBeTruthy();
    expect(screen.queryByText('Ligado')).toBeNull();
  });

  it('o bloco tem no máximo 8 linhas', () => {
    const value = Array.from({ length: 20 }, (_, index) => `linha ${index}`).join('\n');
    render(<Harness setting={key({ chave: 'specs.front_matter', tipo: 'bloco', rotulo: 'Cabeçalho', valor: value })} />);
    expect((screen.getByRole('textbox', { name: 'Cabeçalho' }) as HTMLTextAreaElement).rows).toBe(8);
  });

  it.each([
    ['numero', 'Porta', 8080],
    ['texto', 'Nome', 'x'],
    ['bloco', 'Cabeçalho', 'a'],
    ['lista', 'Palavras', ['a']],
    ['cor', 'Cor', '#0e7490'],
  ] as Array<[CatalogSetting['tipo'], string, CatalogValue]>)('com hideLabel o campo de cada tipo mantém o nome acessível: %s', (tipo, rotulo, valor) => {
    const { container } = render(<SettingInput hideLabel setting={key({ chave: 'x.y', tipo, rotulo, valor })} value={valor} onChange={() => {}} />);
    expect(screen.getByLabelText(rotulo)).toBeTruthy();
    expect(container.querySelector('label')?.className).toContain('labelHidden');
  });

  it('com hideLabel o composto de yaml esconde o rótulo e mantém o nome do grupo', () => {
    const setting = key({ chave: 'documents.light', tipo: 'yaml', rotulo: 'Tema claro', valor: 'bg: "#f3f0fa"' });
    render(<SettingInput hideLabel setting={setting} value={setting.valor} onChange={() => {}} />);
    expect(screen.getByRole('group', { name: 'Tema claro' })).toBeTruthy();
    expect(screen.getByText('Tema claro').className).toContain('labelHidden');
  });

  it('com hideLabel o yaml fora do formato conhecido esconde o rótulo do bloco', () => {
    const setting = key({ chave: 'reviews.diff_reviewers', tipo: 'yaml', rotulo: 'Revisores da diff', valor: '- a: 1' });
    const { container } = render(<SettingInput hideLabel setting={setting} value={setting.valor} onChange={() => {}} />);
    expect(screen.getByRole('textbox', { name: 'Revisores da diff' })).toBeTruthy();
    expect(container.querySelector('label')?.className).toContain('labelHidden');
  });

  it('lista vira tags que se incluem e removem', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'tasks.regression_alert', tipo: 'lista', rotulo: 'Palavras de alerta', valor: ['FAILED', 'error'] })} />);
    fireEvent.click(screen.getByRole('button', { name: 'Remover error' }));
    expect(onChange).toHaveBeenLastCalledWith(['FAILED']);
    const input = screen.getByRole('textbox', { name: 'Palavras de alerta' });
    fireEvent.input(input, { target: { value: 'panicked' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onChange).toHaveBeenLastCalledWith(['FAILED', 'panicked']);
  });

  it('texto vira campo de uma linha', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'documents.brand.name', tipo: 'texto', rotulo: 'Nome da marca', valor: 'Vostok' })} />);
    fireEvent.input(screen.getByRole('textbox', { name: 'Nome da marca' }), { target: { value: 'Outro' } });
    expect(onChange).toHaveBeenCalledWith('Outro');
  });

  it('bloco vira texto de várias linhas', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'specs.front_matter', tipo: 'bloco', rotulo: 'Cabeçalho', valor: 'id: SPEC\nstatus: draft' })} />);
    const area = screen.getByRole('textbox', { name: 'Cabeçalho' }) as HTMLTextAreaElement;
    expect(area.tagName).toBe('TEXTAREA');
    expect(area.rows).toBe(3);
    fireEvent.input(area, { target: { value: 'id: X' } });
    expect(onChange).toHaveBeenCalledWith('id: X');
  });

  it('cor tem seletor e prévia', () => {
    render(<Harness setting={key({ chave: 'documents.brand.primary', tipo: 'cor', rotulo: 'Cor principal', valor: '' })} />);
    expect(screen.getByText('Vazio: usa a cor do harness')).toBeTruthy();
    fireEvent.input(screen.getByLabelText('Seletor de cor: Cor principal'), { target: { value: '#0e7490' } });
    expect(screen.getByRole('img', { name: 'Prévia da cor #0e7490' })).toBeTruthy();
  });

  it('caminho tem o botão Procurar', () => {
    render(<Harness setting={key({ chave: 'main.paths.docs', tipo: 'caminho', rotulo: 'Documentos', caminho: { base: 'harness', alvo: 'pasta' }, valor: '../docs' })} />);
    expect(screen.getByRole('button', { name: 'Procurar Documentos' })).toBeTruthy();
    expect((screen.getByRole('textbox', { name: 'Documentos' }) as HTMLInputElement).value).toBe('../docs');
  });

  it('composto do catálogo abre campo a campo', () => {
    render(<Harness setting={key({ chave: 'tasks.profile_weights', tipo: 'yaml', rotulo: 'Pesos', valor: WEIGHTS })} />);
    expect(screen.getByRole('spinbutton', { name: 'files_create' })).toBeTruthy();
  });

  it('chave fora do catálogo fica no texto YAML', () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} setting={key({ chave: 'tasks.extra_do_usuario', tipo: 'yaml', rotulo: 'extra_do_usuario', catalogo: false, valor: 'a: 1' })} />);
    const area = screen.getByRole('textbox', { name: 'extra_do_usuario' }) as HTMLTextAreaElement;
    expect(area.value).toBe('a: 1');
    expect(screen.queryByRole('spinbutton')).toBeNull();
    expect(screen.queryByRole('textbox', { name: 'a' })).toBeNull();
    fireEvent.input(area, { target: { value: 'a: 2' } });
    expect(onChange).toHaveBeenCalledWith('a: 2');
  });

  it('mostra o erro da chave no campo', () => {
    render(<Harness error="Valor inválido." setting={key({ chave: 'documents.brand.name', tipo: 'texto', rotulo: 'Nome da marca', valor: 'x' })} />);
    expect(screen.getByRole('alert').textContent).toBe('Valor inválido.');
    expect(screen.getByRole('textbox', { name: 'Nome da marca' }).getAttribute('aria-invalid')).toBe('true');
  });
});
