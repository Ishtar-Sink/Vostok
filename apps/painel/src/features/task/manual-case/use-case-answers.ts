import { useEffect, useState } from 'react';
import { marksBody, marksFrom, type Marks, type MarkValue } from '../evidence-review/review-marks';
import type { ManualProgress, ManualResult } from './manual-api';
import type { ManualCaseState } from './use-manual-case';

const NOTE_PAUSE_MS = 600;
const NOT_READ: ManualResult = { ok: false, status: 0, message: 'O andamento do teste ainda não foi lido.' };

export interface CaseAnswers {
  marks: Marks;
  notes: Readonly<Record<string, string>>;
}

export interface CaseAnswersState extends CaseAnswers {
  saving: '' | 'salvando' | 'salvo';
  /** Por que a última gravação falhou; vazio sem falha. */
  failure: string;
  mark(item: string, value: MarkValue | null): void;
  note(item: string, text: string): void;
  /** Grava já o que falta; `null` quando não há nada a gravar. */
  flush(): Promise<ManualResult | null>;
}

export interface AnswersTarget {
  /** Caso aberto; vazio quando a evidência não é um teste manual. */
  key: string;
  /** Códigos dos itens que existem no roteiro. */
  items: readonly string[];
  editable: boolean;
}

/** A tela que mostra o rascunho agora. */
interface DraftView {
  redraw(): void;
  adopt(progress: ManualProgress): void;
}

/** Mudanças de um caso que o servidor ainda não confirmou. */
interface Draft {
  marks: Record<string, MarkValue | null>;
  notes: Record<string, string>;
  /** Contam as mudanças feitas e as já gravadas. */
  edits: number;
  saved: number;
  /** Alguém pediu para gravar o que há até agora. */
  wanted: boolean;
  running: Promise<ManualResult | null> | null;
  saving: CaseAnswersState['saving'];
  failure: string;
  timer?: number;
  progress: ManualProgress | null;
  items: readonly string[];
  save: ManualCaseState['save'];
  view: DraftView | null;
}

/** Rascunhos por caso, fora da tela: na fila, trocar de evidência a desmonta, e a falha não pode levar a marca junto. */
export const heldDrafts = new Map<string, Draft>();

function known<Value>(values: Readonly<Record<string, Value>>, items: readonly string[]): Record<string, Value> {
  return Object.fromEntries(Object.entries(values).filter(([item]) => items.includes(item)));
}

function newDraft({ save, progress }: ManualCaseState, items: readonly string[]): Draft {
  return { marks: {}, notes: {}, edits: 0, saved: 0, wanted: false, running: null, saving: '', failure: '', progress, items, save, view: null };
}

/** O andamento lido com as mudanças por cima; item que saiu do roteiro fica de fora, porque o servidor o recusa. */
function answersOf({ progress, marks, notes, items }: Draft): CaseAnswers {
  const merged = { ...marksFrom(progress?.marcas ?? {}), ...marks };
  const kept = Object.entries(merged).filter((pair): pair is [string, MarkValue] => pair[1] !== null);
  return { marks: known(Object.fromEntries(kept), items), notes: known({ ...progress?.notas, ...notes }, items) };
}

function hasChanges({ edits, saved }: Draft): boolean {
  return edits !== saved;
}

function clearChanges(draft: Draft) {
  window.clearTimeout(draft.timer);
  Object.assign(draft, { marks: {}, notes: {}, saved: draft.edits, failure: '' });
}

/** Uma gravação por vez: o que mudar durante ela vai junto na seguinte. */
async function saveWanted(draft: Draft): Promise<ManualResult | null> {
  let result: ManualResult | null = null;
  while (draft.wanted && hasChanges(draft)) {
    draft.wanted = false;
    draft.saving = 'salvando';
    draft.failure = '';
    draft.view?.redraw();
    const sent = draft.edits;
    const { marks, notes } = answersOf(draft);
    result = await draft.save({ marcas: marksBody(marks) ?? {}, notas: notes });
    if (!result.ok) {
      draft.failure = result.message;
      break;
    }
    draft.saved = sent;
    draft.progress = result.progress;
    draft.view?.adopt(result.progress);
  }
  draft.wanted = false;
  draft.running = null;
  if (result) draft.saving = result.ok ? 'salvo' : '';
  if (!hasChanges(draft)) {
    draft.marks = {};
    draft.notes = {};
  }
  draft.view?.redraw();
  return result;
}

function flushDraft(draft: Draft): Promise<ManualResult | null> {
  window.clearTimeout(draft.timer);
  if (!hasChanges(draft)) return Promise.resolve(null);
  // a gravação troca o andamento inteiro: sem ele lido, apagaria o que já está salvo
  if (!draft.running && !draft.progress) return Promise.resolve(NOT_READ);
  draft.wanted = true;
  draft.running ??= saveWanted(draft);
  return draft.running;
}

/** Ao sair do caso, grava o que falta; o rascunho só fica guardado quando a gravação falha. */
async function leaveDraft(key: string, draft: Draft) {
  draft.view = null;
  await flushDraft(draft);
  if (!draft.view && !hasChanges(draft) && heldDrafts.get(key) === draft) heldDrafts.delete(key);
}

/** Marcas e notas de um teste manual, gravadas a cada mudança. A falha guarda o rascunho, inclusive ao trocar de caso ou fechar a tela. */
export function useCaseAnswers(state: ManualCaseState, { key, items, editable }: AnswersTarget): CaseAnswersState {
  const [, setDrawn] = useState(0);
  const redraw = () => setDrawn((value) => value + 1);
  const draft = heldDrafts.get(key) ?? newDraft(state, items);
  heldDrafts.set(key, draft);
  Object.assign(draft, { progress: state.progress, save: state.save, items });

  // decidido em outro lugar, o servidor recusaria a gravação
  useEffect(() => {
    if (editable || !hasChanges(draft)) return;
    clearChanges(draft);
    redraw();
  }, [editable, key]);

  useEffect(() => {
    heldDrafts.set(key, draft);
    draft.view = { redraw, adopt: state.adopt };
    return () => void leaveDraft(key, draft);
  }, [key]);

  function flush() {
    return flushDraft(draft);
  }

  function mark(item: string, value: MarkValue | null) {
    draft.marks[item] = value;
    draft.edits += 1;
    void flush();
    redraw();
  }

  function note(item: string, text: string) {
    draft.notes[item] = text;
    draft.edits += 1;
    if (draft.saving === 'salvo') draft.saving = '';
    window.clearTimeout(draft.timer);
    draft.timer = window.setTimeout(() => void flush(), NOTE_PAUSE_MS);
    redraw();
  }

  return { ...answersOf(draft), saving: draft.saving, failure: draft.failure, mark, note, flush };
}
