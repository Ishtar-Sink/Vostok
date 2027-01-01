import { sessionToken } from './session-token';
import type { StoryDecided } from './story-api';

/** `status` 0 é a falta de resposta do painel; `message` é o texto da CLI, vazio quando não há. */
export interface StoryFailure {
  ok: false;
  status: number;
  message: string;
}

export type StoryResult = { ok: true; story: StoryDecided } | StoryFailure;

/** A história e a versão dela que estava na tela. */
export interface StoryTarget {
  spec: string;
  story: string;
  version: string;
}

const NO_ANSWER = 0;
const UNREADABLE = 500;

const failure = (status: number, message = ''): StoryFailure => ({ ok: false, status, message });

async function readAnswer(response: Response): Promise<StoryResult> {
  if (!response.ok) return failure(response.status, (await response.text()).trim());
  try {
    return { ok: true, story: (await response.json()) as StoryDecided };
  } catch {
    return failure(UNREADABLE, 'A resposta do painel não pôde ser lida.');
  }
}

async function postDecision({ spec, story }: StoryTarget, action: 'aceitar' | 'recusar', body: object): Promise<StoryResult> {
  try {
    const response = await fetch(`/api/specs/${encodeURIComponent(spec)}/historias/${encodeURIComponent(story)}/${action}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Vostok-Token': sessionToken() },
      body: JSON.stringify(body),
    });
    return await readAnswer(response);
  } catch {
    return failure(NO_ANSWER);
  }
}

export const acceptStory = (spec: string, story: string, version: string): Promise<StoryResult> =>
  postDecision({ spec, story, version }, 'aceitar', { versao: version });

export const rejectStory = (target: StoryTarget, reason: string, tasks: string[]): Promise<StoryResult> =>
  postDecision(target, 'recusar', { versao: target.version, motivo: reason, tarefas: tasks });
