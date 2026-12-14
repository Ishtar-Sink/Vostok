import type { ReactNode } from 'react';
import { useResource } from '../../shared/api';
import type { Overview } from '../../shared/api';
import { navigate, onLinkClick } from '../../shared/router';
import { SeeAllLink } from '../../shared/see-all-link';
import { conferenceHref, workHref } from '../../shared/work-address';
import { LevelChip } from '../../shared/work-item/level-chip';
import { Badge, Button, CardLink, ChevronRightIcon, EmptyState, ErrorState, LoadingState, PageHeader } from '../../ui';
import styles from './home-page.module.css';
import { evidenceTotal, homeSummary } from './home-summary';
import { homeGroups } from './pending-queues';
import type { HomeGroup, WaitingItem } from './pending-queues';
import { waitingAge } from './waiting-age';

/** Máximo de linhas do grupo "Aprovações"; o resto fica atrás de "Ver todas (N)". */
const APPROVALS_LIMIT = 10;
/** Tela Trabalho com o filtro de pendência. */
const APPROVALS_MORE = workHref({ pending: true });

const DATE_FORMAT = new Intl.DateTimeFormat('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' });

function todayLabel(): string {
  const text = DATE_FORMAT.format(new Date());
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const evidenceLabel = (count: number) => `${String(count)} ${count === 1 ? 'evidência' : 'evidências'}`;

function WaitingRow({ item }: { item: WaitingItem }) {
  const age = item.since ? waitingAge(item.since, Date.now()) : undefined;
  const amount = item.quantity ?? (item.evidences ? evidenceLabel(item.evidences) : undefined);
  return (
    <li className={styles.line}>
      <CardLink href={item.href} onClick={onLinkClick} className={styles.row}>
        <LevelChip level={item.level} />
        <b className={styles.action}>{item.action}</b>
        <span className={styles.item}>
          <span className={styles.rowId}>{item.itemId}</span> {item.title}
          {item.note ? <span className={styles.note}> · {item.note}</span> : null}
        </span>
        <span className={styles.amount}>{[amount, age].filter(Boolean).join(' · ')}</span>
        <ChevronRightIcon size={16} />
      </CardLink>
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
  const hasMore = moreHref !== undefined && shown.length < group.items.length;
  return (
    <section aria-labelledby={headingId} className={styles.group}>
      <div className={styles.groupHeader}>
        <h2 id={headingId} className={styles.groupHeading}>
          {group.label}
          <Badge tone="primary" className={styles.count}>
            {group.items.length}
          </Badge>
        </h2>
        {action}
      </div>
      {group.items.length > 0 ? (
        <ul className={styles.rows}>
          {shown.map((item) => (
            <WaitingRow key={item.key} item={item} />
          ))}
        </ul>
      ) : (
        <p className={styles.groupEmpty}>Nenhuma tarefa em execução.</p>
      )}
      {hasMore ? (
        <SeeAllLink href={moreHref} count={group.items.length} className={styles.more} />
      ) : null}
    </section>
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
            limit={group.id === 'approvals' ? APPROVALS_LIMIT : undefined}
            moreHref={APPROVALS_MORE}
            action={group.id === 'attention' ? reviewAll(group) : undefined}
          />
        ))}
    </>
  );
}

export function HomePage({ version }: { version: number }) {
  const overview = useResource<Overview>('/api/visao', version);
  if (overview.kind === 'loading') return <LoadingState label="Carregando o que espera por você" rows={4} />;
  if (overview.kind === 'error') {
    return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;
  }
  const [attention, approvals, running] = homeGroups(overview.data.specs);
  return (
    <div className={styles.page}>
      <PageHeader eyebrow={todayLabel()} title="Início" />
      <Pending groups={[attention, approvals]} />
      <GroupSection group={running} />
    </div>
  );
}
