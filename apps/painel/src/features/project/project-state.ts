import type { ProjectChild, ProjectDetail, ProjectWave } from '../../shared/api';
import type { ItemState } from '../../shared/item-page/item-state-band';
import { statusLabel } from '../../shared/status';
import { projectBadge, projectPhase } from '../projects/project-status';

const CLOSED = ['implemented', 'archived', 'cancelled'];
const NO_AVAL = 'sem aval: confirmação a cada portão';

const plural = (count: number, one: string, many: string) => (count === 1 ? one : many);

function avalOf(autonomy: ProjectDetail['autonomy']): string {
  if (!autonomy) return NO_AVAL;
  return autonomy.revogado ? 'aval revogado' : `aval até ${autonomy.ate}`;
}

function nextOf(data: ProjectDetail): Pick<ItemState, 'nextLabel' | 'next'> {
  const pendencies = data.pendencies.length;
  if (pendencies > 0) return { nextLabel: 'Parado', next: `${pendencies} ${plural(pendencies, 'pendência aberta', 'pendências abertas')}` };
  const open = data.children.find((child) => !CLOSED.includes(child.status));
  if (open) return { nextLabel: 'Próximo passo', next: `${open.id} · ${statusLabel(open.status)}` };
  if (data.children.length > 0) return { nextLabel: 'Fim', next: 'Todas as specs filhas implementadas' };
  return { nextLabel: 'Próximo passo', next: 'Nenhuma spec filha ainda' };
}

function statusOf(data: ProjectDetail): string {
  const reason = data.meta.paused_reason;
  const note = projectPhase(data.meta) === 'paused' && reason ? `: ${reason}` : '';
  const active = Boolean(data.autonomy && !data.autonomy.revogado);
  return `${projectBadge(data.meta).label}${note}${active ? ' · condução autônoma' : ''}`;
}

/** A faixa "O essencial" do projeto, derivada do que a API já entrega. */
export function projectState(data: ProjectDetail): ItemState {
  const done = data.children.filter((child) => ['implemented', 'archived'].includes(child.status)).length;
  const pendencies = data.pendencies.length;
  return {
    progress: data.children.length ? { done, total: data.children.length, unit: 'specs concluídas' } : null,
    status: statusOf(data),
    ...nextOf(data),
    aval: avalOf(data.autonomy),
    avalOn: Boolean(data.autonomy),
    blocked: false,
    pendency: '',
    wait: pendencies > 0 ? { label: `Ver ${pendencies} ${plural(pendencies, 'pendência', 'pendências')}`, section: 'pendencias' } : null,
  };
}

export interface WaveGroup { title: string; children: ProjectChild[] }

export function groupByWave(children: ProjectChild[], waves: ProjectWave[]): WaveGroup[] {
  const waveOf = new Map<string, number>();
  for (const wave of waves) for (const item of wave.specs) if (item.spec) waveOf.set(item.spec, wave.wave);
  const groups = waves
    .map((wave) => ({ title: `Onda ${String(wave.wave)}`, children: children.filter((child) => waveOf.get(child.id) === wave.wave) }))
    .filter((group) => group.children.length > 0);
  const loose = children.filter((child) => !waveOf.has(child.id));
  if (groups.length === 0) return loose.length > 0 ? [{ title: '', children: loose }] : [];
  return loose.length > 0 ? [...groups, { title: 'Sem onda', children: loose }] : groups;
}
