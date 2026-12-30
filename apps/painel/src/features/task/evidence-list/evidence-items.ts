import type { EvidenceReview, FileRef, ManualEvidence, ReviewStatus, TaskDetail } from '../../../shared/api';
import type { BadgeTone } from '../../../ui/badge/badge';

export interface EvidenceNotes {
  title?: string;
  proof?: string;
  expect?: string;
  excerpt?: string;
  failure?: string;
  shows?: string;
  covers?: string;
  whereToLook?: string;
  reproduce?: string;
  objective?: string;
  done?: string;
  must?: string[];
  failsIf?: string;
  edges?: string;
  prepare?: string[];
  steps?: string[];
  before?: string[];
  /** `Bordas:` em lista, no teste manual; em frase, fica em `edges`. */
  edgeItems?: string[];
}

type ListNote = 'must' | 'prepare' | 'steps' | 'before' | 'edgeItems';
type TextNote = Exclude<keyof EvidenceNotes, ListNote>;

const LIST_FIELDS: Record<string, ListNote> = { Deve: 'must', Preparar: 'prepare', Passos: 'steps', Antes: 'before', Bordas: 'edgeItems' };

const NOTE_FIELDS: Record<string, TextNote> = { Título: 'title', Prova: 'proof', Espera: 'expect', Trecho: 'excerpt', Falha: 'failure',
  Mostra: 'shows',
  Cobre: 'covers',
  'Onde olhar': 'whereToLook',
  Reproduzir: 'reproduce',
  Objetivo: 'objective',
  Feito: 'done',
  'Falha se': 'failsIf',
  Bordas: 'edges',
};

const LIST_OPEN = /^\s{2,}- (Deve|Preparar|Passos|Antes|Bordas):\s*$/;
const LIST_ITEM = /^\s{2,}\d+\.\s+(.*)$/;

/** Lê os subitens de cada evidência na seção `### Evidências` da verificação; o painel só mostra o que a tarefa escreveu. */
export function evidenceNotes(verification: string): Map<string, EvidenceNotes> {
  const notes = new Map<string, EvidenceNotes>();
  let inSection = false;
  let current: EvidenceNotes | null = null;
  let list: string[] | null = null;
  for (const line of verification.split('\n')) {
    if (line.startsWith('#')) {
      inSection = /^###\s+Evidências\s*$/.test(line);
      current = null;
      list = null;
      continue;
    }
    if (!inSection) continue;
    const opened = line.match(/^- `([^`]+)`/);
    if (opened) {
      current = {};
      list = null;
      notes.set(opened[1], current);
      continue;
    }
    const listed = line.match(LIST_OPEN);
    if (current && listed) {
      list = [];
      current[LIST_FIELDS[listed[1]]] = list;
      continue;
    }
    const item = line.match(LIST_ITEM);
    if (list && item) {
      list.push(item[1]);
      continue;
    }
    list = null;
    const field = line.match(/^\s{2,}- (Título|Prova|Espera|Trecho|Falha se|Falha|Mostra|Cobre|Onde olhar|Reproduzir|Objetivo|Feito|Bordas):\s*(.*)$/);
    if (field && current) current[NOTE_FIELDS[field[1]]] = field[2];
  }
  return notes;
}

export type EvidenceCategory = 'a-conferir' | 'bloqueadas' | 'nao-geradas' | 'recusadas' | 'conferidas';

export const CATEGORIES: { id: EvidenceCategory; label: string; hint: string; tone: BadgeTone; one: string; many: string }[] = [
  { id: 'a-conferir', label: 'A conferir', hint: 'aguardam decisão', tone: 'warning', one: 'a conferir', many: 'a conferir' },
  { id: 'bloqueadas', label: 'Bloqueadas', hint: 'aguardam o teste', tone: 'neutral', one: 'bloqueada', many: 'bloqueadas' },
  { id: 'nao-geradas', label: 'Não geradas', hint: 'aguardam o agente', tone: 'neutral', one: 'não gerada', many: 'não geradas' },
  { id: 'recusadas', label: 'Recusadas', hint: 'em correção', tone: 'danger', one: 'recusada', many: 'recusadas' },
  { id: 'conferidas', label: 'Conferidas', hint: '', tone: 'success', one: 'conferida', many: 'conferidas' },
];

export const IMAGE = /\.(png|jpe?g|gif|webp)$/i;
export const VIDEO = /\.(mp4|webm|mov)$/i;

/** Rótulo curto do tipo da evidência, como o usuário a confere. */
export function kindLabel(kind: string, name: string): string {
  if (VIDEO.test(name)) return 'Vídeo';
  if (kind === 'diff') return 'Diff';
  if (kind === 'print') return 'Print';
  if (kind === 'manual') return 'Manual';
  if (kind.startsWith('automática')) return 'Log';
  return IMAGE.test(name) ? 'Print' : 'Log';
}

/** A evidência espera a decisão do usuário; o teste manual sem resultado também. */
export function awaitsDecision(status?: ReviewStatus): boolean {
  return status === 'a conferir' || status === 'falta testar';
}

export function categoryOf(status?: ReviewStatus): EvidenceCategory {
  if (awaitsDecision(status)) return 'a-conferir';
  if (status === 'bloqueada') return 'bloqueadas';
  if (status === 'não gerada') return 'nao-geradas';
  if (status === 'recusada') return 'recusadas';
  return 'conferidas';
}

export interface EvidenceEntry {
  name: string;
  id: string;
  title: string;
  kind: string;
  kindLabel: string;
  category: EvidenceCategory;
  review?: EvidenceReview;
  file?: FileRef;
  manual?: ManualEvidence;
  notes: EvidenceNotes;
}

/** Evidências da tarefa na ordem da verificação, com as sem conferência no fim e sem repetir nomes. */
export function evidenceEntries(detail: TaskDetail): EvidenceEntry[] {
  const notes = evidenceNotes(detail.files.verificacao ?? '');
  const manuals = detail.manual_evidence ?? [];
  const seen = new Set<string>();
  const entries: EvidenceEntry[] = [];
  const add = (name: string, review?: EvidenceReview) => {
    if (seen.has(name)) return;
    seen.add(name);
    const manual = manuals.find((item) => item.name === name);
    const file = detail.evidence.find((item) => item.name === name);
    const kind = review?.kind ?? (manual ? 'manual' : '');
    const entryNotes = notes.get(name) ?? {};
    entries.push({
      name,
      id: review?.id ?? '',
      title: entryNotes.title ?? name,
      kind,
      kindLabel: kindLabel(kind, name),
      category: categoryOf(review?.status),
      review,
      file,
      manual,
      notes: entryNotes,
    });
  };
  for (const review of detail.reviews ?? []) add(review.name, review);
  for (const file of detail.evidence) add(file.name);
  for (const manual of manuals) add(manual.name);
  return entries;
}
