import { useRef, useState } from 'react';
import { answerQuestion, type AnswerChoice } from './questions-api';
import type { Question, QuestionsDocument } from './questions-types';

export interface Draft {
  comment?: string;
  other?: string;
  otherMode?: boolean;
  otherError?: boolean;
}

export interface Notice {
  text: string;
  alert: boolean;
}

const CONFLICT = 409;

export const commentOf = (question: Question, draft: Draft) => draft.comment ?? question.vigente?.comentario ?? '';

export const otherOf = (question: Question, draft: Draft) => draft.other ?? (question.vigente?.opcao === 'outro' ? question.vigente.texto : '');

const isLocked = (question: Question) => question.estado === 'bloqueada' || question.estado === 'nao_se_aplica';

interface AnswerFlowInput {
  scope: string;
  replace: (document: QuestionsDocument) => void;
  reload: () => Promise<void>;
}

/** Rascunhos por pergunta e a gravação de uma resposta por vez; os rascunhos ficam aqui para sobreviver à troca de pergunta e ao recarregar. */
export function useAnswerFlow({ scope, replace, reload }: AnswerFlowInput) {
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const busy = useRef(false);
  const latest = useRef(drafts);
  latest.current = drafts;

  const patchDraft = (id: string, patch: Draft) => setDrafts((all) => ({ ...all, [id]: { ...all[id], ...patch } }));

  async function send(question: Question, choice: AnswerChoice) {
    busy.current = true;
    setSaving(true);
    const result = await answerQuestion(scope, question.id, choice, commentOf(question, latest.current[question.id] ?? {}), question.sha256);
    busy.current = false;
    setSaving(false);
    if (result.ok) {
      replace(result.document);
      setNotice(null);
      patchDraft(question.id, { otherError: false });
      return;
    }
    if (result.status === CONFLICT) await reload();
    setNotice({ text: result.message, alert: true });
  }

  function submit(question: Question, choice: AnswerChoice) {
    if (busy.current || isLocked(question)) return;
    if ('outro' in choice && choice.outro.trim() === '') {
      patchDraft(question.id, { otherError: true, otherMode: true });
      return;
    }
    void send(question, choice);
  }

  function saveComment(question: Question) {
    if (!question.vigente) return;
    const { opcao, texto } = question.vigente;
    submit(question, opcao === 'outro' ? { outro: texto } : { opcao });
  }

  return { saving, notice, drafts, patchDraft, submit, saveComment };
}
