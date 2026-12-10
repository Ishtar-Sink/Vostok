import { Ban, Columns2, Play } from 'lucide-react';
import { AlertTriangleIcon, CheckIcon, CircleAlertIcon, CircleCheckIcon, ClockIcon, EyeIcon, FileIcon, InfoIcon, PencilIcon } from '../../ui/icons';
import { createIcon } from '../../ui/icons/icon';

export const Columns2Icon = createIcon(Columns2, 'Columns2Icon');
export const PlayIcon = createIcon(Play, 'PlayIcon');
export const BanIcon = createIcon(Ban, 'BanIcon');

type IconComponent = typeof InfoIcon;

const STATUS_ICON: Record<string, IconComponent> = {
  draft: PencilIcon,
  refined: PencilIcon,
  approved: CheckIcon,
  planned: CheckIcon,
  pending: ClockIcon,
  queued: ClockIcon,
  in_progress: PlayIcon,
  validating: PlayIcon,
  awaiting_review: EyeIcon,
  executed: CircleCheckIcon,
  implemented: CircleCheckIcon,
  done: CircleCheckIcon,
  blocked: AlertTriangleIcon,
  failed: CircleAlertIcon,
  cancelled: BanIcon,
  archived: FileIcon,
};

/** Ícone do status de uma tarefa ou spec; um status sem ícone próprio usa o de informação. */
export function statusIcon(status: string): IconComponent {
  return STATUS_ICON[status] ?? InfoIcon;
}
