import type { AllSettings } from '../../shared/api';
import type { Draft } from './settings-draft';
import { changeSummary } from './settings-summary';

export type BarNotice =
  | { kind: 'saved'; files: string[] }
  | { kind: 'refused'; text: string; conflict: boolean; fields: boolean };

export type BarState =
  | { kind: 'idle'; discard: boolean; save: boolean }
  | { kind: 'changes'; count: number; categories: string[]; structural: number; discard: boolean; save: boolean }
  | { kind: 'invalid'; fields: number; discard: boolean; save: boolean }
  | { kind: 'saving'; count: number; discard: boolean; save: boolean }
  | { kind: 'saved'; files: string[]; discard: boolean; save: boolean }
  | { kind: 'refused'; text: string; conflict: boolean; canJump: boolean; discard: boolean; save: boolean };

export interface BarInput {
  data: AllSettings;
  draft: Draft;
  errors: Record<string, string>;
  saving: boolean;
  notice: BarNotice | null;
}

/** O que a barra de salvar mostra, pela prioridade: salvando, recusa, erro, salvo, mudanças e nada. */
export function barState({ data, draft, errors, saving, notice }: BarInput): BarState {
  const summary = changeSummary(data, draft);
  const invalid = Object.keys(errors).length;
  if (saving) return { kind: 'saving', count: summary.count, discard: false, save: false };
  if (notice?.kind === 'refused' && (!notice.fields || invalid > 0 || notice.text !== '')) {
    const text = notice.text || `O servidor recusou ${invalid} ${invalid === 1 ? 'campo' : 'campos'}. Corrija e salve de novo.`;
    return { kind: 'refused', text, conflict: notice.conflict, canJump: invalid > 0, discard: true, save: true };
  }
  if (invalid > 0) return { kind: 'invalid', fields: invalid, discard: true, save: false };
  if (notice?.kind === 'saved') return { kind: 'saved', files: notice.files, discard: false, save: false };
  if (summary.count > 0) return { kind: 'changes', ...summary, discard: true, save: true };
  return { kind: 'idle', discard: false, save: false };
}
