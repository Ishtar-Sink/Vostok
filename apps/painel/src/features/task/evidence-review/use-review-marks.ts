import { useState } from 'react';
import { awaitsDecision, type EvidenceEntry, type EvidenceNotes } from '../evidence-list/evidence-items';
import { useCaseAnswers, type CaseAnswersState } from '../manual-case/use-case-answers';
import { canChangeCase, isBeforeStart, isManualCase, useManualCase, type ManualCaseState } from '../manual-case/use-manual-case';
import { BEFORE_PREFIX, itemCodes, requiredItems, type Marks, type MarkValue } from './review-marks';

const NO_MARKS: Marks = {};

export interface MarksSource {
  spec: string;
  task: string;
  taskStatus: string;
  archived: boolean;
  entry: EvidenceEntry;
  /** Conta as releituras da evidência. */
  version: number;
  /** A evidência espera a decisão nesta tela. */
  open: boolean;
  /** Muda quando as marcas da evidência que não é manual deixam de valer. */
  markKey: string;
}

export interface ReviewMarks {
  marks: Marks;
  mark: (item: string, value: MarkValue | null) => void;
  required: string[];
  /** Os itens que decidem recebem marca. */
  editable: boolean;
  /** Os itens do Antes recebem marca. */
  beforeEditable: boolean;
  /** Não há o que decidir ainda: o andamento não foi lido ou a tarefa não começou. */
  waiting: boolean;
  /** A evidência com o hash do que está na tela. */
  shown: EvidenceEntry;
  manualCase: ManualCaseState;
  answers: CaseAnswersState;
}

function scriptItems(notes: EvidenceNotes): string[] {
  return [...itemCodes(notes.before, BEFORE_PREFIX), ...requiredItems(notes, true)];
}

function withHash(entry: EvidenceEntry, sha256?: string): EvidenceEntry {
  if (sha256 === undefined || !entry.review || !awaitsDecision(entry.review.status)) return entry;
  return { ...entry, review: { ...entry.review, sha256 } };
}

/** Marcas em uso na tela: as do teste manual ficam gravadas; as das demais evidências, só na memória. */
export function useReviewMarks({ spec, task, taskStatus, archived, entry, version, open, markKey }: MarksSource): ReviewMarks {
  const manual = isManualCase(entry);
  const manualCase = useManualCase(manual && !archived ? { spec, task, id: entry.id } : null, version);
  const changeable = manual && canChangeCase(entry, taskStatus, archived);
  const answers = useCaseAnswers(manualCase, { key: manual ? `${spec}/${task}/${entry.id}` : '', items: scriptItems(entry.notes), editable: changeable });
  const [held, setHeld] = useState({ key: markKey, marks: NO_MARKS });
  const marks = held.key === markKey ? held.marks : NO_MARKS;
  const read = manualCase.progress !== null;
  const early = manual && isBeforeStart(taskStatus);
  const shared = {
    required: requiredItems(entry.notes, manual),
    waiting: early || (manual && open && !read),
    shown: withHash(entry, manualCase.progress?.sha256),
    manualCase,
    answers,
  };
  if (manual) {
    return { ...shared, marks: answers.marks, mark: answers.mark, editable: changeable && read && !early, beforeEditable: changeable && read };
  }

  function mark(item: string, value: MarkValue | null) {
    const next = { ...marks };
    if (value === null) delete next[item];
    else next[item] = value;
    setHeld({ key: markKey, marks: next });
  }

  return { ...shared, marks, mark, editable: open, beforeEditable: false };
}
