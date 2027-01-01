import { useState } from 'react';
import { useResource, type Resource, type SpecDetail } from '../../shared/api';
import { ItemHeader } from '../../shared/item-page/item-header';
import { ItemNotices, type ItemNotice } from '../../shared/item-page/item-notices';
import { ItemTabs, useItemTabs } from '../../shared/item-page/item-tabs';
import { SpecLine } from '../../shared/item-page/spec-line';
import page from '../../shared/page.module.css';
import { onLinkClick } from '../../shared/router';
import { STORY_STATES } from '../../shared/status';
import type { StoryDetail } from '../../shared/story-api';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { StoryHistory, StoryTasks } from './story-criteria';
import { StoryDecision } from './story-decision';
import { withoutCodeMarks } from './story-map';
import { StorySummaryTab } from './story-summary';

const ANCHORS = {};
const GONE = 'Esta história não existe mais';
const STALE: ItemNotice = { tone: 'warning', title: 'Sem atualização: o painel não respondeu.', text: 'A tela mostra a última leitura.' };
const GONE_NOTICE: ItemNotice = { tone: 'warning', title: GONE, text: 'A tela mostra a última leitura dela.' };

const unreadNotice = (text: string): ItemNotice => ({ tone: 'warning', title: 'Histórias não puderam ser lidas', text });

/** O último valor que existiu: a falha de uma releitura não apaga o que a pessoa já escreveu na tela. */
function useLast<T>(value: T | null): T | null {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) setLast(value);
  return value ?? last;
}

interface StoryPageProps {
  spec: string;
  story: string;
  version: number;
}

/** Página da história: o que ela entrega, as provas de cada critério e a decisão sobre ela. */
export function StoryPage({ spec, story, version }: StoryPageProps) {
  const resource: Resource<SpecDetail> = useResource<SpecDetail>(`/api/specs/${encodeURIComponent(spec)}`, version);
  const detail = useLast(resource.kind === 'ready' ? resource.data : null);
  const found = useLast(detail?.stories?.find(({ id }) => id === story) ?? null);

  if (!detail) {
    if (resource.kind !== 'error') return <LoadingState label={`Carregando ${story}`} rows={8} />;
    return <ErrorState title={`Não foi possível abrir ${story}`} description={resource.message} retryLabel="Tentar de novo" onRetry={resource.retry} />;
  }
  const unread = detail.stories_error ? [unreadNotice(detail.stories_error)] : [];
  if (!found) return unread.length > 0 ? <ItemNotices notices={unread} /> : <MissingStory spec={spec} />;

  const gone = !detail.stories?.some(({ id }) => id === story);
  const missing = gone && unread.length === 0 ? [GONE_NOTICE] : [];
  const stale = resource.kind === 'error' ? [STALE] : [];
  return <StoryContent detail={detail} story={found} readOnly={gone} notices={[...unread, ...missing, ...stale]} onReload={resource.retry} />;
}

function MissingStory({ spec }: { spec: string }) {
  const href = `/specs/${spec}`;
  return <EmptyState title={GONE} description={`A ${spec} não tem esta história.`} action={<a href={href} onClick={onLinkClick}>{`Abrir a ${spec}`}</a>} />;
}

interface StoryContentProps {
  detail: SpecDetail;
  story: StoryDetail;
  /** A história sumiu da última leitura: nada pode ser decidido. */
  readOnly: boolean;
  notices: ItemNotice[];
  onReload: () => void;
}

function StoryContent({ detail, story, readOnly, notices, onReload }: StoryContentProps) {
  const tabs = useItemTabs('story', ANCHORS);
  const spec = detail.meta.id;
  const { label, tone } = STORY_STATES[story.state];
  return (
    <div className={page.stack}>
      <ItemHeader
        level="story"
        id={story.id}
        status={story.state === 'planned' ? 'pending' : story.state}
        statusLabel={label}
        statusTone={tone}
        title={withoutCodeMarks(story.title)}
        lead={withoutCodeMarks(story.value)}
        archived={detail.archived}
      >
        <SpecLine spec={spec} title={detail.meta.title} />
      </ItemHeader>
      <ItemNotices notices={notices} />
      <StoryDecision detail={detail} story={story} readOnly={readOnly} onReload={onReload} />
      <ItemTabs
        state={tabs}
        level="story"
        label="Abas da história"
        tabs={[
          { id: 'resumo', label: 'Resumo', panel: <StorySummaryTab detail={detail} story={story} /> },
          { id: 'tarefas', label: 'Tarefas', count: story.tasks.length, panel: <StoryTasks spec={spec} story={story} /> },
          { id: 'conducao', label: 'Condução', panel: <StoryHistory story={story} /> },
        ]}
      />
    </div>
  );
}
