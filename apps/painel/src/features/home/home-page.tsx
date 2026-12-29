import type { ReactNode } from 'react';
import { useResource } from '../../shared/api';
import type { Overview, Resource } from '../../shared/api';
import { useConferenceQueue, type ConferenceQueue } from '../../shared/review-queue-api';
import { navigate, onLinkClick } from '../../shared/router';
import { SeeAllLink } from '../../shared/see-all-link';
import { conferenceHref, workHref } from '../../shared/work-address';
import { LevelChip } from '../../shared/work-item/level-chip';
import { Badge, Button, Card, ChevronRightIcon, EmptyState, ErrorState, EyeIcon, LoadingState, PageHeader } from '../../ui';
import { LaterError } from '../conference/conference-later';
import { openLabel, useQuestionScopes } from '../questions/questions-scopes';
import { ActionIcon } from './home-icons';
import styles from './home-page.module.css';
import { countOf, evidenceTotal, homeSummary } from './home-summary';
import { homeGroups, laterGroup } from './pending-queues';
import type { GroupId, HomeGroup, Verb, WaitingItem } from './pending-queues';
import { waitingAge } from './waiting-age';

/** Máximo de linhas dos grupos "Aprovações" e "Para olhar depois"; o resto fica atrás de "Ver todas (N)". */
const ROWS_LIMIT = 10;
/** Tela Trabalho com o filtro de pendência. */
const APPROVALS_MORE = workHref({ pending: true });
/** Botão de destino da linha: só o bloqueio e a conferência têm; as demais usam a seta. */
const GO_LABEL: Partial<Record<Verb, string>> = { unblock: 'Abrir', review: 'Conferir', look: 'Olhar' };
/** Texto ao lado do nome do grupo. */
const GROUP_HINT: Partial<Record<GroupId, string>> = { attention: 'Agente em espera', running: 'Sem ação pendente', later: 'Não bloqueia nada' };

const DATE_FORMAT = new Intl.DateTimeFormat('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' });

function todayLabel(): string {
  const text = DATE_FORMAT.format(new Date());
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const evidenceLabel = (count: number) => `${String(count)} ${count === 1 ? 'evidência' : 'evidências'}`;

function WaitingRow({ item }: { item: WaitingItem }) {
  const age = item.since ? waitingAge(item.since, Date.now()) : undefined;
  const amount = item.quantity ?? (item.questions ? openLabel(item.questions) : undefined) ?? (item.evidences ? evidenceLabel(item.evidences) : undefined);
  const goLabel = GO_LABEL[item.verb];
  return (
    <li className={styles.line}>
      <a href={item.href} onClick={onLinkClick} className={styles.row}>
        <LevelChip level={item.level} />
        <span className={styles.act} data-tone={item.verb === 'unblock' ? 'danger' : undefined}>
          <ActionIcon action={item.action} />
          <b className={styles.action}>{item.action}</b>
        </span>
        <span className={styles.item}>
          <span className={styles.rowId}>{item.itemId}</span>
          <span className={styles.text}>
            <span className={styles.title}>{item.title}</span>
            {item.note ? <span className={styles.why}>{item.note}</span> : null}
          </span>
        </span>
        <span className={styles.amount}>{[amount, age].filter(Boolean).join(' · ')}</span>
        {goLabel ? <span className={styles.go}>{goLabel}</span> : <ChevronRightIcon size={16} />}
      </a>
    </li>
  );
}

interface GroupSectionProps {
  group: HomeGroup;
  limit?: number;
  moreHref?: string;
  action?: ReactNode;
}

function GroupSection({ group, limit, moreHref, action }: GroupSectionProps) {
  const headingId = `grupo-${group.id}`;
  const shown = limit === undefined ? group.items : group.items.slice(0, limit);
  const total = countOf(group.items);
  const hint = GROUP_HINT[group.id];
  const hasMore = moreHref !== undefined && shown.length < group.items.length;
  return (
    <Card as="section" aria-labelledby={headingId} className={styles.group} data-urgent={group.id === 'attention' ? 'true' : undefined}>
      <div className={styles.groupHeader}>
        <h2 id={headingId} className={styles.groupHeading}>
          {group.label}
          <Badge tone="primary" className={styles.count}>
            {total}
          </Badge>
        </h2>
        {hint ? <span className={styles.hint}>{hint}</span> : null}
        {action}
      </div>
      <ul className={styles.rows}>
        {shown.map((item) => (
          <WaitingRow key={item.key} item={item} />
        ))}
      </ul>
      {hasMore ? <SeeAllLink href={moreHref} count={total} className={styles.more} /> : null}
    </Card>
  );
}

function Summary({ total, text }: { total: number; text: string }) {
  return (
    <p className={styles.summary}>
      <b>{total}</b> {text}
    </p>
  );
}

function reviewAll(group: HomeGroup): ReactNode {
  const total = evidenceTotal(group.items);
  if (total === 0) return undefined;
  return (
    <Button
      variant="primary"
      icon={<EyeIcon size={16} />}
      className={styles.reviewAll}
      onClick={() => {
        navigate(conferenceHref());
      }}
    >
      {`Conferir tudo (${String(total)})`}
    </Button>
  );
}

function Pending({ groups }: { groups: [HomeGroup, HomeGroup] }) {
  const { total, text } = homeSummary(groups[0].items, groups[1].items);
  if (total === 0) return <EmptyState title="Sem pendências" description="Bloqueios, conferências e aprovações aparecem aqui." />;
  return (
    <>
      <Summary total={total} text={text} />
      {groups
        .filter((group) => group.items.length > 0)
        .map((group) => (
          <GroupSection
            key={group.id}
            group={group}
            limit={group.id === 'approvals' ? ROWS_LIMIT : undefined}
            moreHref={APPROVALS_MORE}
            action={group.id === 'attention' ? reviewAll(group) : undefined}
          />
        ))}
    </>
  );
}

function laterAction(total: number): ReactNode {
  return (
    <>
      <Badge tone="info">Aprovada pela máquina</Badge>
      <Button variant="secondary" icon={<EyeIcon size={16} />} className={styles.reviewAll} onClick={() => navigate(conferenceHref({ later: true }))}>
        {`Olhar todos (${String(total)})`}
      </Button>
    </>
  );
}

function LaterSection({ queue }: { queue: Resource<ConferenceQueue> }) {
  if (queue.kind === 'loading') return null;
  if (queue.kind === 'error') return <LaterError message={queue.message} onRetry={queue.retry} />;
  const group = laterGroup(queue.data);
  if (group.items.length === 0) return null;
  return <GroupSection group={group} limit={ROWS_LIMIT} moreHref={conferenceHref({ later: true })} action={laterAction(countOf(group.items))} />;
}

export function HomePage({ version }: { version: number }) {
  const overview = useResource<Overview>('/api/visao', version);
  const scopes = useQuestionScopes(version);
  const later = useConferenceQueue(version, true);
  if (overview.kind === 'loading') return <LoadingState label="Carregando as pendências" rows={4} />;
  if (overview.kind === 'error') {
    return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;
  }
  const [attention, approvals, running] = homeGroups(overview.data.specs, scopes);
  return (
    <div className={styles.page}>
      <PageHeader eyebrow={todayLabel()} title="Início" />
      <Pending groups={[attention, approvals]} />
      <LaterSection queue={later} />
      {running.items.length > 0 ? <GroupSection group={running} /> : null}
    </div>
  );
}
