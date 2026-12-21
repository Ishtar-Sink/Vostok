import { createElement, useEffect, useState } from 'react';
import { vi } from 'vitest';
import { QuestionsPage } from './question-page';
import type { Question, QuestionReply, QuestionsDocument } from './questions-types';

export function question(overrides: Partial<Question> = {}): Question {
  return {
    id: 'Q-01',
    escopo: 'SPEC-001',
    sha256: 'h-spec',
    rodada: 1,
    estado: 'pendente',
    motivo: '',
    titulo: 'Onde gravar?',
    decide: 'Escolher onde gravar.',
    opcoes: [
      { id: 'A', rotulo: 'Arquivo', consequencia: 'Painel e chat usam o mesmo arquivo.' },
      { id: 'B', rotulo: 'Navegador', consequencia: 'Sem paridade com o chat.' },
    ],
    recomendada: 'A',
    porque: 'Paridade com o chat.',
    vigente: null,
    historico: [],
    ...overrides,
  };
}

export function reply(opcao: string, overrides: Partial<QuestionReply> = {}): QuestionReply {
  return { opcao, texto: '', comentario: '', origem: 'painel', data: new Date(2026, 11, 19, 19, 30).toISOString(), ...overrides };
}

export function answered(id: string, opcao: string, overrides: Partial<Question> = {}): Question {
  return question({ id, estado: 'respondida', vigente: reply(opcao), ...overrides });
}

export function documentOf(perguntas: Question[], herdadas: Question[] = [], overrides: Partial<QuestionsDocument> = {}): QuestionsDocument {
  const pending = perguntas.filter((item) => item.estado === 'pendente');
  return {
    escopo: 'SPEC-001',
    arquivo: 'work/perguntas/SPEC-001.yml',
    decisoes: 'work/decisoes/SPEC-001.md',
    sha256: 'h-spec',
    total: perguntas.length,
    pendentes: pending.length,
    proxima: pending[0]?.id ?? null,
    perguntas,
    herdadas,
    ...overrides,
  };
}

export interface MockRoute {
  status: number;
  json?: unknown;
  text?: string;
}

export interface MockCall {
  url: string;
  method: string;
  body: Record<string, unknown> | null;
  headers: Record<string, string>;
}

type RouteReply = MockRoute | ((call: MockCall) => MockRoute);

/** Responde por "MÉTODO caminho"; caminho sem rota devolve 404 em texto. */
export function mockFetch(routes: Record<string, RouteReply>): MockCall[] {
  const calls: MockCall[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      const body = typeof init?.body === 'string' ? (JSON.parse(init.body) as Record<string, unknown>) : null;
      const call: MockCall = { url, method, body, headers: (init?.headers ?? {}) as Record<string, string> };
      calls.push(call);
      const route = routes[`${method} ${url}`];
      if (!route) return new Response('sem rota', { status: 404 });
      const served = typeof route === 'function' ? route(call) : route;
      const payload = served.json !== undefined ? JSON.stringify(served.json) : (served.text ?? '');
      return new Response(payload, { status: served.status });
    }),
  );
  return calls;
}

/** A tela ligada ao endereço: a troca de pergunta por `navigate` volta a renderizar. */
export function QuestionsHarness({ scope = 'SPEC-001' }: { scope?: string }) {
  const readView = () => new URLSearchParams(window.location.search).get('pergunta');
  const [view, setView] = useState(readView);
  useEffect(() => {
    const update = () => setView(readView());
    window.addEventListener('popstate', update);
    return () => window.removeEventListener('popstate', update);
  }, []);
  return createElement(QuestionsPage, { scope, view, version: 0 });
}
