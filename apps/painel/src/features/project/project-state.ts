import type { ProjectDetail } from '../../shared/api';
import type { ItemState } from '../../shared/item-page/item-state-band';
import { statusLabel } from '../../shared/status';
import { projectStatusLabel } from '../projects/project-status';

const CLOSED = ['implemented', 'archived', 'cancelled'];
const NO_AVAL = 'sem aval: o agente espera você a cada portão';

const plural = (count: number, one: string, many: string) => (count === 1 ? one : many);

function avalOf(autonomy: ProjectDetail['autonomy']): string {
  if (!autonomy) return NO_AVAL;
  return autonomy.revogado ? 'aval revogado' : `aval até ${autonomy.ate}`;
}

function nextOf(data: ProjectDetail): Pick<ItemState, 'nextLabel' | 'next'> {
  const pendencies = data.pendencies.length;
  if (pendencies > 0) return { nextLabel: 'Parado', next: `${pendencies} ${plural(pendencies, 'pendência espera', 'pendências esperam')} você` };
  const open = data.children.find((child) => !CLOSED.includes(child.status));
  if (open) return { nextLabel: 'Próximo passo', next: `${open.id} · ${statusLabel(open.status)}` };
  if (data.children.length > 0) return { nextLabel: 'Fim', next: 'Todas as specs filhas implementadas' };
  return { nextLabel: 'Próximo passo', next: 'Nenhuma spec filha ainda' };
}

/** A faixa "O essencial" do projeto, derivada do que a API já entrega. */
export function projectState(data: ProjectDetail): ItemState {
  const done = data.children.filter((child) => ['implemented', 'archived'].includes(child.status)).length;
  const active = Boolean(data.autonomy && !data.autonomy.revogado);
  const pendencies = data.pendencies.length;
  return {
    progress: data.children.length ? { done, total: data.children.length, unit: 'filhos' } : null,
    status: `${projectStatusLabel(data.meta.status)}${active ? ' · andando sozinho' : ''}`,
    ...nextOf(data),
    aval: avalOf(data.autonomy),
    avalOn: Boolean(data.autonomy),
    blocked: false,
    pendency: '',
    wait: pendencies > 0 ? { label: `Ver ${pendencies} ${plural(pendencies, 'pendência', 'pendências')}`, section: 'pendencias' } : null,
  };
}
