import { Fragment, useMemo } from 'react';
import type { SpecDetail, TaskSummary } from '../../shared/api';
import { FactGrid, ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import { Markdown } from '../../shared/markdown';
import { buildReferences } from '../../shared/references';
import type { StoryDetail, StoryTask } from '../../shared/story-api';
import { storyHref, taskPath } from '../../shared/work-address';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { Badge } from '../../ui/badge/badge';
import { CriteriaSection, Link, lookHref, printsText } from './story-criteria';
import { withoutCodeMarks } from './story-map';
import styles from './story-page.module.css';
import { proofsText, releasedBy, storyRequirements, type StoryRequirement } from './story-summary-data';

interface SummaryProps {
  detail: SpecDetail;
  story: StoryDetail;
}

function Links({ ids, href }: { ids: string[]; href: (id: string) => string }) {
  return ids.map((id, index) => (
    <Fragment key={id}>
      {index > 0 ? ', ' : null}
      <Link href={href(id)}>{id}</Link>
    </Fragment>
  ));
}

function StoryFacts({ detail, story }: SummaryProps) {
  const spec = detail.meta.id;
  const look = lookHref(spec, story);
  const stories = (ids: string[]) => (ids.length > 0 ? <Links ids={ids} href={(id) => storyHref(spec, id)} /> : 'nenhuma história');
  return (
    <ItemCardSection title="Dados da história">
      <FactGrid
        facts={[
          ['Andamento', `${String(story.done)} de ${String(story.total)} ${story.total === 1 ? 'tarefa' : 'tarefas'}`],
          ['Provas', proofsText(story)],
          ['Para olhar depois', look ? <Link href={look}>{printsText(story.to_look.length)}</Link> : 'nada'],
          ['Depende de', stories(story.depends_on)],
          ['Libera', stories(releasedBy(detail, story))],
        ]}
      />
    </ItemCardSection>
  );
}

function Outcome({ title, text }: { title: string; text: string }) {
  if (!text) return null;
  return (
    <div>
      <h3 className={styles.outcome}>{title}</h3>
      <Markdown source={text} />
    </div>
  );
}

/** O que a tarefa entrega: a descrição e, depois de escrita, a entrega com os problemas. */
function Delivery({ spec, task, summary }: { spec: string; task: StoryTask; summary?: TaskSummary }) {
  const subtasks = task.status === 'done' || task.cancel_reason ? undefined : summary?.subtasks;
  return (
    <li className={styles.task}>
      <div className={styles.taskHead}>
        <Link href={taskPath(spec, task.id)}>{`${task.id} · ${withoutCodeMarks(task.title)}`}</Link>
        <StatusBadge status={task.status} />
        {subtasks ? <span className={styles.muted}>{`${String(subtasks.done)} de ${String(subtasks.total)} subtarefas prontas`}</span> : null}
      </div>
      {summary?.description ? <p className={styles.line}>{withoutCodeMarks(summary.description)}</p> : null}
      {task.cancel_reason ? <p className={styles.muted}>{`Não entregue: ${task.cancel_reason}`}</p> : null}
      <Outcome title="O que foi executado" text={task.executed} />
      <Outcome title="Problemas encontrados" text={task.problems} />
    </li>
  );
}

function Requirement({ spec, requirement }: { spec: string; requirement: StoryRequirement }) {
  const { id, text, state, tasks } = requirement;
  return (
    <li className={styles.test}>
      <span className={styles.id}>{id}</span>
      <div className={styles.proofs}>
        <span>{text}</span>
        <div className={styles.proof}>
          <Badge tone={state.tone}>{state.label}</Badge>
          <span><Links ids={tasks} href={(task) => taskPath(spec, task)} /></span>
        </div>
      </div>
    </li>
  );
}

/** Aba Resumo: o que a história entrega, as provas de cada critério e os requisitos que ela atende. */
export function StorySummaryTab({ detail, story }: SummaryProps) {
  const spec = detail.meta.id;
  const references = useMemo(() => buildReferences(detail.markdown), [detail.markdown]);
  const requirements = storyRequirements(detail, story, references);
  return (
    <ItemCard>
      <StoryFacts detail={detail} story={story} />
      <ItemCardSection title="O que a história entrega">
        <ul className={styles.list}>
          {story.tasks.map((task) => <Delivery key={task.id} spec={spec} task={task} summary={detail.tasks.find(({ id }) => id === task.id)} />)}
        </ul>
      </ItemCardSection>
      <CriteriaSection spec={spec} story={story} references={references} />
      {requirements.length > 0 ? (
        <ItemCardSection title="Requisitos atendidos">
          <ul aria-label="Requisitos da história" className={styles.requirements}>
            {requirements.map((requirement) => <Requirement key={requirement.id} spec={spec} requirement={requirement} />)}
          </ul>
        </ItemCardSection>
      ) : null}
    </ItemCard>
  );
}
