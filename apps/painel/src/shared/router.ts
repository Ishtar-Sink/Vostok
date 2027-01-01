import { useEffect, useState } from 'react';
import { knownTab, TAB_PARAM, type ItemLevel } from './item-tabs';
import { parseConferenceEntry, parseWorkParams, workHref, type ConferenceEntry, type WorkParams } from './work-address';

export type Route =
  | { page: 'dashboard' }
  | { page: 'work'; params: WorkParams }
  | { page: 'conference'; entry: ConferenceEntry }
  | { page: 'projects' }
  | { page: 'project'; id: string; tab?: string }
  | { page: 'specs' }
  | { page: 'spec'; id: string; view: 'documento' | 'plano'; tab?: string }
  | { page: 'story'; spec: string; story: string; tab?: string }
  | { page: 'tasks' }
  /** `spec` nula é a tarefa avulsa (`QT-NNN`). */
  | { page: 'task'; spec: string | null; task: string; tab?: string }
  | { page: 'subtask'; spec: string | null; task: string; subtask: string }
  | { page: 'documents' }
  | { page: 'settings' }
  | { page: 'questions'; scope: string; view: string | null }
  | { page: 'missing' };

const SPEC_VIEWS = ['documento', 'plano'] as const;
const QUICK_ID = /^QT-\d+$/;

export function parseRoute(pathname: string, search = ''): Route {
  const parts = pathname.split('/').filter(Boolean).map(decodeURIComponent);
  const [first, second, third, fourth] = parts;
  const tabOf = (level: ItemLevel) => {
    const tab = knownTab(level, new URLSearchParams(search).get(TAB_PARAM));
    return tab ? { tab } : {};
  };
  if (parts.length === 0) return { page: 'dashboard' };
  if (first === 'trabalho' && parts.length === 1) return { page: 'work', params: parseWorkParams(search) };
  if (first === 'conferir' && parts.length === 1) return { page: 'conference', entry: parseConferenceEntry(search) };
  if (first === 'documentos' && parts.length === 1) return { page: 'documents' };
  if (first === 'configuracoes' && parts.length === 1) return { page: 'settings' };
  if (first === 'projetos' && parts.length === 1) return { page: 'projects' };
  if (first === 'projetos' && parts.length === 2) return { page: 'project', id: second, ...tabOf('project') };
  if (first === 'specs' && parts.length === 1) return { page: 'specs' };
  if (first === 'specs' && third === 'quadro' && parts.length === 3) return { page: 'tasks' };
  if (first === 'specs' && parts.length <= 3) {
    const view = (SPEC_VIEWS as readonly string[]).includes(third ?? '') ? (third as (typeof SPEC_VIEWS)[number]) : 'documento';
    return { page: 'spec', id: second, view, ...tabOf('spec') };
  }
  // Endereço antigo do plano, de antes de ele virar uma aba da spec.
  if (first === 'planos' && parts.length === 2) return { page: 'spec', id: second, view: 'plano' };
  if (first === 'historias' && parts.length === 3) return { page: 'story', spec: second, story: third, ...tabOf('story') };
  if (first === 'tarefas' && parts.length === 1) return { page: 'tasks' };
  if (first === 'tarefas' && parts.length === 2 && QUICK_ID.test(second)) return { page: 'task', spec: null, task: second, ...tabOf('task') };
  // O ID separa a subtarefa da avulsa da tarefa de spec, que tem o mesmo número de trechos.
  if (first === 'tarefas' && parts.length === 3 && QUICK_ID.test(second)) return { page: 'subtask', spec: null, task: second, subtask: third };
  if (first === 'tarefas' && parts.length === 4 && !QUICK_ID.test(second)) return { page: 'subtask', spec: second, task: third, subtask: fourth };
  if (first === 'tarefas' && parts.length === 3) return { page: 'task', spec: second, task: third, ...tabOf('task') };
  if (first === 'refinar' && parts.length === 2 && /^(SPEC|PRJ)-\d+$/.test(second)) {
    return { page: 'questions', scope: second, view: new URLSearchParams(search).get('pergunta') };
  }
  return { page: 'missing' };
}

/** Endereço do Trabalho para os endereços antigos de lista e do quadro da spec; os demais não mudam. */
export function redirectOf(pathname: string, search = ''): string | null {
  const [first, id, third, ...rest] = pathname.split('/').filter(Boolean).map(decodeURIComponent);
  const pending = parseWorkParams(search).pending;
  if (first === 'projetos' && id === undefined) return workHref({ pending });
  if (first === 'specs' && id === undefined) return workHref({ view: 'lista', pending });
  if (first === 'tarefas' && id === undefined) {
    return workHref({ view: 'quadro', level: 'tarefas', pending, search: new URLSearchParams(search).get('spec') ?? '' });
  }
  if (first === 'specs' && third === 'quadro' && id && rest.length === 0) return workHref({ view: 'quadro', level: 'tarefas', search: id });
  return null;
}

/** Troca o endereço antigo pelo novo sem criar entrada no histórico, para o Voltar não prender. */
export function applyRedirect() {
  const target = redirectOf(window.location.pathname, window.location.search);
  if (target) window.history.replaceState(window.history.state, '', target);
}

export function readSearchParam(name: string): string | null {
  return new URLSearchParams(window.location.search).get(name);
}

export function writeSearchParam(name: string, value: string | null) {
  const params = new URLSearchParams(window.location.search);
  if (value === null) params.delete(name);
  else params.set(name, value);
  const search = params.toString();
  window.history.replaceState(window.history.state, '', `${window.location.pathname}${search ? `?${search}` : ''}${window.location.hash}`);
}

export function useSearchParam(name: string): [string | null, (value: string | null) => void] {
  const [value, setValue] = useState(() => readSearchParam(name));
  useEffect(() => {
    const update = () => setValue(readSearchParam(name));
    window.addEventListener('popstate', update);
    return () => window.removeEventListener('popstate', update);
  }, [name]);
  const set = (next: string | null) => {
    writeSearchParam(name, next);
    setValue(next);
  };
  return [value, set];
}

const RESTORE_INTERVAL_MS = 50;
const RESTORE_TRIES = 40;
let restoreTimer = 0;

/** Rola até a posição e tenta de novo enquanto a página ainda não tem altura para chegar nela. */
export function restoreScroll(top: number) {
  window.clearTimeout(restoreTimer);
  let tries = 0;
  const attempt = () => {
    window.scrollTo(0, top);
    tries += 1;
    if (Math.abs(window.scrollY - top) > 1 && tries < RESTORE_TRIES) {
      restoreTimer = window.setTimeout(attempt, RESTORE_INTERVAL_MS);
    }
  };
  attempt();
}

export function installScrollRestoration(): () => void {
  if ('scrollRestoration' in window.history) window.history.scrollRestoration = 'manual';
  const onPopState = (event: PopStateEvent) => {
    const top = (event.state as { scroll?: unknown } | null)?.scroll;
    if (typeof top === 'number') restoreScroll(top);
  };
  window.addEventListener('popstate', onPopState);
  return () => window.removeEventListener('popstate', onPopState);
}

export function navigate(href: string) {
  window.clearTimeout(restoreTimer);
  const current = typeof window.history.state === 'object' ? window.history.state : null;
  window.history.replaceState({ ...current, scroll: window.scrollY }, '');
  window.history.pushState(null, '', href);
  window.dispatchEvent(new PopStateEvent('popstate'));
  if (!href.includes('#')) window.scrollTo(0, 0);
}

export function useRoute(): Route {
  const [route, setRoute] = useState(() => {
    applyRedirect();
    return parseRoute(window.location.pathname, window.location.search);
  });
  useEffect(() => {
    const update = () => {
      applyRedirect();
      setRoute(parseRoute(window.location.pathname, window.location.search));
    };
    window.addEventListener('popstate', update);
    const uninstall = installScrollRestoration();
    return () => {
      window.removeEventListener('popstate', update);
      uninstall();
    };
  }, []);
  return route;
}

/** Link interno sem recarregar a página; com Ctrl ou o botão do meio, o navegador abre normalmente. */
export function onLinkClick(event: React.MouseEvent<HTMLAnchorElement>) {
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
  event.preventDefault();
  navigate(event.currentTarget.getAttribute('href') ?? '/');
}
