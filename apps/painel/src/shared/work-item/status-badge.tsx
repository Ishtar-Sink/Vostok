import { Pause, Play } from 'lucide-react';
import { Badge, type BadgeTone } from '../../ui/badge/badge';
import { createIcon } from '../../ui/icons/icon';
import { AlertTriangleIcon, CheckIcon, CircleAlertIcon, CircleCheckIcon, ClockIcon, EyeIcon, FileIcon, InfoIcon, PencilIcon } from '../../ui/icons';
import { showArchivedBadge, statusLabel, statusTone, STORY_STATES } from '../status';
import type { StoryState } from '../story-api';
import styles from './status-badge.module.css';

const PlayIcon = createIcon(Play, 'PlayIcon');
const PauseIcon = createIcon(Pause, 'PauseIcon');

const STATUS_ICONS: Record<string, typeof InfoIcon> = {
  draft: PencilIcon,
  refined: PencilIcon,
  approved: CheckIcon,
  planned: CheckIcon,
  pending: ClockIcon,
  queued: ClockIcon,
  in_progress: PlayIcon,
  validating: PlayIcon,
  awaiting_review: EyeIcon,
  blocked: AlertTriangleIcon,
  executed: CircleCheckIcon,
  done: CircleCheckIcon,
  implemented: CircleCheckIcon,
  archived: FileIcon,
  cancelled: CircleAlertIcon,
  failed: CircleAlertIcon,
  project_running: PlayIcon,
  project_paused: PauseIcon,
  accepted: CircleCheckIcon,
  ready: EyeIcon,
  held: ClockIcon,
  rejected: AlertTriangleIcon,
};

/** Selo de status com ícone; a primeira letra do rótulo sai maiúscula só no CSS. */
export function StatusBadge({ status, label, tone, archived = false }: { status: string; label?: string; tone?: BadgeTone; archived?: boolean }) {
  const Icon = STATUS_ICONS[status] ?? InfoIcon;
  return (
    <>
      <Badge tone={tone ?? statusTone(status)} className={styles.root}>
        <Icon size={16} />
        <span className={styles.label}>{label ?? statusLabel(status)}</span>
      </Badge>
      {showArchivedBadge(status, archived) ? <Badge tone="neutral">Arquivada</Badge> : null}
    </>
  );
}

/** Selo do estado da história; "a fazer" usa o relógio, porque o visto de `planned` diria que está pronta. */
export function StoryBadge({ state, archived }: { state: StoryState; archived?: boolean }) {
  const { label, tone } = STORY_STATES[state];
  return <StatusBadge status={state === 'planned' ? 'pending' : state} label={label} tone={tone} archived={archived} />;
}
