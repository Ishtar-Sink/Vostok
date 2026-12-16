import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting, CatalogValue } from '../../shared/api';
import { SettingField } from './setting-field';

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute('open', '');
  };
});
afterEach(cleanup);

const WARNING = 'Mudar isto quebra as tarefas existentes.';
const YAML_VALUE = 'bg: "#f3f0fa"';

function key(partial: Partial<CatalogSetting> & Pick<CatalogSetting, 'chave' | 'tipo' | 'rotulo' | 'valor'>): CatalogSetting {
  return { arquivo: 'main.yml', ajuda: 'Ajuda da chave', categoria: 'Teste', nivel: 'essencial', subgrupo: null, estrutural: false, ...partial };
}

function show(setting: CatalogSetting, extra: { changed?: boolean; note?: string; onUndo?: (chave: string) => void } = {}) {
  return render(
    <SettingField setting={setting} value={setting.valor} changed={extra.changed} note={extra.note} onChange={() => {}} onUndo={extra.onUndo ?? (() => {})} />,
  );
}

const structural = key({ chave: 'tasks.change_subsection', tipo: 'texto', rotulo: 'Subseção de mudanças', estrutural: true, aviso: WARNING, valor: 'Mudar' });

describe('SettingField', () => {
  it('mostra o nome, a descrição e a chave à esquerda e o controle à direita', () => {
    const { container } = show(key({ chave: 'main.panel_port', tipo: 'numero', rotulo: 'Porta do painel', valor: 4173 }));
    const left = container.querySelector('[data-column="label"]') as HTMLElement;
    const right = container.querySelector('[data-column="control"]') as HTMLElement;
    const name = screen.getByText('Porta do painel', { selector: 'p' });
    expect(left.contains(name)).toBe(true);
    expect(name.closest('label')).toBeNull();
    expect(left.textContent).toContain('Ajuda da chave');
    expect(left.querySelector('code')?.textContent).toBe('main.panel_port');
    expect(right.contains(screen.getByRole('spinbutton', { name: 'Porta do painel' }))).toBe(true);
  });

  it.each<[string, CatalogSetting, () => void]>([
    ['numero', key({ chave: 'a.n', tipo: 'numero', rotulo: 'Número', valor: 1 }), () => expect(screen.getByRole('spinbutton', { name: 'Número' })).toBeTruthy()],
    ['booleano', key({ chave: 'a.b', tipo: 'booleano', rotulo: 'Liga', valor: false }), () => {
      expect(screen.getByRole('switch', { name: 'Liga' })).toBeTruthy();
      expect(screen.getByText('Desligado')).toBeTruthy();
    }],
    ['opcoes de 3 valores', key({ chave: 'a.o', tipo: 'opcoes', rotulo: 'Três', opcoes: ['a', 'b', 'c'], valor: 'a' }), () => expect(screen.getAllByRole('radio')).toHaveLength(3)],
    ['opcoes de 4 valores', key({ chave: 'a.p', tipo: 'opcoes', rotulo: 'Quatro', opcoes: ['a', 'b', 'c', 'd'], valor: 'a' }), () => {
      expect(screen.getByRole('button', { name: /Quatro/ }).getAttribute('aria-haspopup')).toBe('listbox');
      expect(screen.queryAllByRole('radio')).toHaveLength(0);
    }],
    ['lista', key({ chave: 'a.l', tipo: 'lista', rotulo: 'Lista', valor: ['a'] }), () => {
      expect(screen.getByRole('textbox', { name: 'Lista' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Remover a' })).toBeTruthy();
    }],
    ['texto', key({ chave: 'a.t', tipo: 'texto', rotulo: 'Texto', valor: 'x' }), () => expect(screen.getByRole('textbox', { name: 'Texto' })).toBeTruthy()],
    ['bloco', key({ chave: 'a.bl', tipo: 'bloco', rotulo: 'Bloco', valor: 'x' }), () => expect(screen.getByRole('textbox', { name: 'Bloco' }).tagName).toBe('TEXTAREA')],
    ['yaml', key({ chave: 'documents.light', tipo: 'yaml', rotulo: 'Tema', valor: YAML_VALUE }), () => expect(screen.getByRole('group', { name: 'Tema' })).toBeTruthy()],
    ['caminho', key({ chave: 'a.c', tipo: 'caminho', rotulo: 'Pasta', caminho: { base: 'harness', alvo: 'pasta' }, valor: '../x' }), () => expect(screen.getByRole('button', { name: 'Procurar Pasta' })).toBeTruthy()],
    ['cor', key({ chave: 'a.cor', tipo: 'cor', rotulo: 'Cor', valor: '#0e7490' }), () => expect(screen.getByLabelText('Seletor de cor: Cor')).toBeTruthy()],
  ])('o controle do tipo %s é o do estudo', (_name, setting, check) => {
    show(setting);
    check();
  });

  it('a chave estrutural mostra o selo com o aviso no title e sem o aviso completo', () => {
    show(structural);
    expect(screen.getByText('Estrutural').getAttribute('title')).toBe(WARNING);
    expect(screen.queryByText(WARNING)).toBeNull();
  });

  it('depois da mudança a chave estrutural mostra o aviso completo', () => {
    show(structural, { changed: true });
    expect(screen.getAllByText(WARNING)).toHaveLength(1);
    expect(screen.getByText('Estrutural').getAttribute('title')).toBe(WARNING);
  });

  it('o campo alterado ganha o traço e Alterado · Desfazer', () => {
    const { container } = show(structural, { changed: true });
    expect((container.firstElementChild as HTMLElement).getAttribute('data-changed')).toBe('true');
    expect(screen.getByText(/Alterado ·/)).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Desfazer' })).toBeTruthy();
  });

  it('Desfazer chama onUndo com a chave', () => {
    const onUndo = vi.fn<(chave: string) => void>();
    show(structural, { changed: true, onUndo });
    fireEvent.click(screen.getByRole('button', { name: 'Desfazer' }));
    expect(onUndo).toHaveBeenCalledWith('tasks.change_subsection');
  });

  it('o campo sem mudança não mostra Alterado nem Desfazer', () => {
    const { container } = show(structural);
    expect((container.firstElementChild as HTMLElement).hasAttribute('data-changed')).toBe(false);
    expect(screen.queryByText(/Alterado/)).toBeNull();
    expect(screen.queryByRole('button', { name: 'Desfazer' })).toBeNull();
  });

  it('a nota da chave aparece embaixo do controle', () => {
    const { container } = show(key({ chave: 'main.panel_port', tipo: 'numero', rotulo: 'Porta do painel', valor: 4173 }), { note: 'Vale na próxima vez.' });
    const right = container.querySelector('[data-column="control"]') as HTMLElement;
    expect(right.textContent).toContain('Vale na próxima vez.');
  });

  it('o pedido pelo chat continua com o botão de copiar', () => {
    const value: CatalogValue = 'Vostok';
    show(key({ chave: 'documents.brand.name', tipo: 'texto', rotulo: 'Nome', skill: { nome: 'customize-documents', pedido: 'customize a marca' }, valor: value }));
    expect(screen.getByText('customize a marca')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Copiar o pedido' })).toBeTruthy();
  });

  it('marca os trechos achados no nome, na descrição e na chave quando recebe terms', () => {
    const setting = key({ chave: 'documents.cutoff_hour', tipo: 'texto', rotulo: 'Horário de corte', ajuda: 'Hora do corte', valor: '18:00' });
    const { container, unmount } = render(<SettingField setting={setting} value="18:00" terms={['horario']} onChange={() => {}} onUndo={() => {}} />);
    expect([...container.querySelectorAll('mark')].map((item) => item.textContent)).toEqual(['Horário']);
    unmount();
    const plain = render(<SettingField setting={setting} value="18:00" onChange={() => {}} onUndo={() => {}} />);
    expect(plain.container.querySelector('mark')).toBeNull();
  });
});
