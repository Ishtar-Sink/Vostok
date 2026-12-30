import { useEffect, useRef, useState } from 'react';
import { BEFORE_START_STATUSES } from '../../../shared/attention';
import { awaitsDecision, type EvidenceEntry } from '../evidence-list/evidence-items';
import { readProgress, removeAttachment, saveAnswers, sendAttachment, type CaseRef, type ManualAttachment, type ManualProgress, type ManualResult, type SavedAnswers, type Stage } from './manual-api';

interface CaseView {
  progress: ManualProgress | null;
  /** Por que a leitura falhou; vazio sem falha. */
  failure: string;
  /** Há envio ou remoção em andamento. */
  busy: boolean;
  /** Situação do envio ou da remoção, para o leitor de tela. */
  status: string;
  error: string;
  notices: string[];
}

export interface ManualCaseState extends CaseView {
  send: (files: File[], stage: Stage) => void;
  remove: (item: ManualAttachment) => Promise<void>;
  /** Troca as marcas e notas do caso, na mesma fila dos anexos. */
  save: (answers: SavedAnswers) => Promise<ManualResult>;
  /** Mostra o andamento de uma gravação que terminou. */
  adopt: (progress: ManualProgress) => void;
  retry: () => void;
}

/** Contagem dos envios de um caso, do primeiro arquivo até a fila dele esvaziar. */
interface Batch {
  total: number;
  finished: number;
  accepted: number;
  errors: string[];
}

const EMPTY: CaseView = { progress: null, failure: '', busy: false, status: '', error: '', notices: [] };
const CLOSED = ['done', 'cancelled'];
const NO_CASE: ManualResult = { ok: false, status: 0, message: 'Nenhum teste manual aberto.' };

/** Gravações começadas e terminadas, de qualquer tela: a leitura que atravessa uma delas pode trazer o estado de antes. */
const WRITES = { count: 0 };

/** O teste manual tem tela própria; sem o ID, as rotas dele não respondem. */
export function isManualCase({ kind, id }: EvidenceEntry): boolean {
  return kind === 'manual' && Boolean(id);
}

/** Antes de a tarefa começar só existe o resultado de antes, e o servidor recusa decidir. */
export function isBeforeStart(taskStatus: string): boolean {
  return BEFORE_START_STATUSES.includes(taskStatus);
}

/** Marcar, anotar, anexar e remover valem até a decisão. */
export function canChangeCase({ review }: EvidenceEntry, taskStatus: string, archived: boolean): boolean {
  return !archived && !CLOSED.includes(taskStatus) && awaitsDecision(review?.status);
}

function withProgress(view: CaseView, progress: ManualProgress): CaseView {
  return { ...view, progress, failure: '', notices: [...new Set([...view.notices, ...progress.avisos])] };
}

function sendingText(file: File, { finished, total }: Batch): string {
  return total === 1 ? `Enviando ${file.name}…` : `Enviando ${file.name} (${finished + 1} de ${total})…`;
}

function sentText(accepted: number): string {
  if (accepted === 0) return '';
  return accepted === 1 ? '1 arquivo anexado.' : `${accepted} arquivos anexados.`;
}

/** Andamento de um teste manual. Com `ref` nulo, não busca nada. */
export function useManualCase(ref: CaseRef | null, version: number): ManualCaseState {
  const key = ref ? `${ref.spec}/${ref.task}/${ref.id}` : '';
  const [held, setHeld] = useState({ key, view: EMPTY });
  const [attempt, setAttempt] = useState(0);
  const line = useRef<Promise<unknown>>(Promise.resolve());
  const batches = useRef(new Map<string, Batch>());

  if (held.key !== key) setHeld({ key, view: { ...EMPTY, busy: batches.current.has(key) } });

  /** Só muda o caso que ainda está na tela. */
  function change(update: (view: CaseView) => CaseView) {
    setHeld((now) => (now.key === key ? { key, view: update(now.view) } : now));
  }

  useEffect(() => {
    if (!ref) return undefined;
    const before = WRITES.count;
    let alive = true;
    void readProgress(ref).then((result) => {
      if (!alive) return;
      if (WRITES.count !== before) setAttempt((value) => value + 1);
      else change((view) => (result.ok ? withProgress(view, result.progress) : { ...view, failure: result.message }));
    });
    return () => {
      alive = false;
    };
  }, [key, version, attempt]);

  /** Uma gravação por vez, na ordem em que foram pedidas. */
  function write(start: () => Promise<ManualResult>): Promise<ManualResult> {
    const result = line.current.then(async () => {
      WRITES.count += 1;
      const answer = await start();
      WRITES.count += 1;
      return answer;
    });
    line.current = result;
    return result;
  }

  async function sendOne(target: CaseRef, file: File, stage: Stage, batch: Batch) {
    const result = await write(() => {
      change((view) => ({ ...view, busy: true, status: sendingText(file, batch) }));
      return sendAttachment(target, file, stage);
    });
    batch.finished += 1;
    if (result.ok) batch.accepted += 1;
    else batch.errors.push(result.message);
    const over = batch.finished === batch.total;
    if (over) batches.current.delete(key);
    change((view) => ({
      ...(result.ok ? withProgress(view, result.progress) : view),
      busy: !over,
      status: over ? sentText(batch.accepted) : view.status,
      error: batch.errors.join('; '),
    }));
  }

  function send(files: File[], stage: Stage) {
    if (!ref) return;
    const batch = batches.current.get(key) ?? { total: 0, finished: 0, accepted: 0, errors: [] };
    batches.current.set(key, batch);
    batch.total += files.length;
    change((view) => ({ ...view, busy: true, error: batch.errors.join('; ') }));
    for (const file of files) void sendOne(ref, file, stage, batch);
  }

  async function remove(item: ManualAttachment): Promise<void> {
    if (!ref) return;
    change((view) => ({ ...view, busy: true, status: '', error: '' }));
    const result = await write(() => removeAttachment(ref, item));
    change((view) => ({
      ...(result.ok ? withProgress(view, result.progress) : view),
      busy: batches.current.has(key),
      status: result.ok ? `${item.arquivo} removido.` : '',
      error: result.ok ? '' : result.message,
    }));
  }

  async function save(answers: SavedAnswers): Promise<ManualResult> {
    if (!ref) return NO_CASE;
    return write(() => saveAnswers(ref, answers));
  }

  function adopt(progress: ManualProgress) {
    change((view) => withProgress(view, progress));
  }

  function retry() {
    change((view) => ({ ...view, failure: '' }));
    setAttempt((value) => value + 1);
  }

  return { ...(held.key === key ? held.view : EMPTY), send, remove, save, adopt, retry };
}
