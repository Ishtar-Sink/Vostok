import { useResource } from '../../shared/api';
import type { Overview } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { SeeAllLink } from '../../shared/see-all-link';
import { LevelChip } from '../../shared/work-item/level-chip';
import { Badge, CardLink, ChevronRightIcon, EmptyState, ErrorState, LoadingState, PageHeader } from '../../ui';
import styles from './home-page.module.css';
import { homeGroups } from './pending-queues';
import type { HomeGroup, WaitingItem } from './pending-queues';
import { waitingAge } from './waiting-age';

/** Máximo de linhas do grupo "Aprovações"; o resto fica atrás de "Ver todas (N)". */
const APPROVALS_LIMIT = 10;
/** Tela Trabalho com o filtro de pendência (o parâmetro é o do endereço `/trabalho`). */
const APPROVALS_MORE = '/projetos?pendencia=1';

const DATE_FORMAT = new Intl.DateTimeFormat('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' });

function todayLabel(): string {
  const text = DATE_FORMAT.format(new Date());
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function WaitingRow({ item }: { item: WaitingItem }) {
  const age = item.since ? waitingAge(item.since, Date.now()) : undefined;
  return (
    <li>
      <CardLink href={item.href} onClick={onLinkClick} className={styles.row}>
        <span className={styles.rowText}>
          <b>{item.action}</b>
          <span>
            <LevelChip level={item.level} /> <span className={styles.rowId}>{item.itemId}</span> · {item.title}
          </span>
        </span>
        <span className={styles.rowMeta}>
          {age ? <span>{age}</span> : null}
          <ChevronRightIcon size={16} />
        </span>
      </CardLink>
    </li>
  );
}

interface GroupSectionProps {
  group: HomeGroup;
  limit?: number;
  moreHref?: string;
}

function GroupSection({ group, limit, moreHref }: GroupSectionProps) {
  const headingId = `grupo-${group.id}`;
  const shown = limit === undefined ? group.items : group.items.slice(0, limit);
  const hasMore = moreHref !== undefined && shown.length < group.items.length;
  return (
    <section aria-labelledby={headingId} className={styles.group}>
      <h2 id={headingId} className={styles.groupHeading}>
        {group.label}
        <Badge tone="primary" className={styles.count}>
          {group.items.length}
        </Badge>
      </h2>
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

function Summary({ total }: { total: number }) {
  return (
    <p className={styles.summary}>
      <b>{total}</b> {total === 1 ? 'pendência' : 'pendências'}
    </p>
  );
}

function Pending({ total, groups }: { total: number; groups: HomeGroup[] }) {
  if (total === 0) return <EmptyState title="Sem pendências" description="Bloqueios, conferências e aprovações aparecem aqui." />;
  return (
    <>
      <Summary total={total} />
      {groups
        .filter((group) => group.items.length > 0)
        .map((group) => (
          <GroupSection key={group.id} group={group} limit={group.id === 'approvals' ? APPROVALS_LIMIT : undefined} moreHref={APPROVALS_MORE} />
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
  const total = attention.items.length + approvals.items.length;
  return (
    <div className={styles.page}>
      <PageHeader eyebrow={todayLabel()} title="Início" />
      <Pending total={total} groups={[attention, approvals]} />
      <GroupSection group={running} />
    </div>
  );
}
