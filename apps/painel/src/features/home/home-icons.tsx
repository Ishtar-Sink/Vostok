import { Play } from 'lucide-react';
import { AlertTriangleIcon, ClockIcon, EyeIcon } from '../../ui/icons';
import { createIcon } from '../../ui/icons/icon';

const PlayIcon = createIcon(Play, 'PlayIcon');

const ACTION_ICONS: Partial<Record<string, typeof EyeIcon>> = {
  Destravar: AlertTriangleIcon,
  Conferir: EyeIcon,
  'Olhar depois': EyeIcon,
  'Em execução': PlayIcon,
  'Aguarda o agente': ClockIcon,
};

/** Ícone da ação da linha do Início; as aprovações não têm. */
export function ActionIcon({ action }: { action: string }) {
  const Icon = ACTION_ICONS[action];
  return Icon ? <Icon size={16} /> : null;
}
