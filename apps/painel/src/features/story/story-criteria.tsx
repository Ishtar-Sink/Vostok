import { formatDateTime } from '../../shared/api';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import type { Reference, ReferenceIndex } from '../../shared/references';
import { onLinkClick } from '../../shared/router';
import { STORY_SITUATIONS } from '../../shared/status';
import type { StoryCriterion, StoryDecision, StoryDetail, StoryProofRef, StoryTask } from '../../shared/story-api';
import { conferenceHref, evidenceHref, taskPath } from '../../shared/work-address';
import { StatusBadge, StoryBadge } from '../../shared/work-item/status-badge';
import { Badge } from '../../ui/badge/badge';
import { criterionSentence, withoutCodeMarks } from './story-map';
import styles from './story-page.module.css';

export interface StoryPartProps {
  spec: string;
  story: StoryDetail;
}

const RESULTS: Record<StoryDecision['result'], string> = { accepted: 'aceita', rejected: 'recusada', voided: 'aceite anulado' };
const ORIGINS: Record<StoryDecision['origin'], string> = { chat: 'no chat', painel: 'no painel', '': '' };

export const printsText = (count: number): string => `${String(count)} ${count === 1 ? 'print' : 'prints'}`;

/** O primeiro print por olhar da história, na lista "Para olhar depois"; `null` sem nenhum. */
export function lookHref(spec: string, { to_look }: StoryDetail): string | null {
  const [first] = to_look;
  return first ? conferenceHref({ later: true, spec, task: first.task, evidence: first.id }) : null;
}

export function Link({ href, children }: { href: string; children: string }) {
  return <a href={href} className={styles.link} onClick={onLinkClick}>{children}</a>;
}

function Proof({ spec, story, proof }: StoryPartProps & { proof: StoryProofRef }) {
  const found = story.evidences.find(({ task, id }) => task === proof.task && id === proof.id);
  const situation = found ? STORY_SITUATIONS[found.situation] : null;
  const title = found?.title ? ` · ${withoutCodeMarks(found.title)}` : '';
  return (
    <li className={styles.proof}>
      <Link href={evidenceHref(spec, proof.task, proof.id)}>{`${proof.task} ${proof.id}${title}`}</Link>
      {found?.kind ? <span className={styles.muted}>{found.kind}</span> : null}
      {situation ? <Badge tone={situation.tone}>{situation.label}</Badge> : null}
    </li>
  );
}

/** O nome do caso de teste na spec, para o `CT-NN` não ficar sozinho. */
function CaseName({ reference }: { reference?: Reference }) {
  const name = reference?.text ?? reference?.fields[0]?.[1];
  return name ? <span>{name}</span> : null;
}

function Criterion({ criterion, references, ...part }: StoryPartProps & { criterion: StoryCriterion; references: ReferenceIndex }) {
  return (
    <li className={styles.criterion}>
      <p className={styles.sentence}>{criterionSentence(criterion)}</p>
      <ul className={styles.tests}>
        {criterion.tests.map(({ id, evidences }) => (
          <li key={id} className={styles.test}>
            <span className={styles.id}>{id}</span>
            <div className={styles.proofs}>
              <CaseName reference={references.get(id)} />
              {evidences.length === 0 ? (
                <span className={styles.muted}>sem evidência</span>
              ) : (
                <ul aria-label={`Evidências do ${id}`} className={styles.proofs}>
                  {evidences.map((proof) => <Proof key={`${proof.task}/${proof.id}`} {...part} proof={proof} />)}
                </ul>
              )}
            </div>
          </li>
        ))}
      </ul>
    </li>
  );
}

/** Cada critério da história com as provas dele. */
export function CriteriaSection({ references, ...part }: StoryPartProps & { references: ReferenceIndex }) {
  return (
    <ItemCardSection title="Critérios e evidências">
      <ul className={styles.list}>
        {part.story.criteria.map((criterion) => <Criterion key={criterionSentence(criterion)} {...part} criterion={criterion} references={references} />)}
      </ul>
    </ItemCardSection>
  );
}

function TaskLine({ spec, task }: { spec: string; task: StoryTask }) {
  return (
    <li className={styles.task}>
      <div className={styles.taskHead}>
        <Link href={taskPath(spec, task.id)}>{`${task.id} · ${withoutCodeMarks(task.title)}`}</Link>
        <StatusBadge status={task.status} />
      </div>
      {task.cancel_reason ? <p className={styles.muted}>{`Não entregue: ${task.cancel_reason}`}</p> : null}
    </li>
  );
}

/** Aba Tarefas: o que a história entregou e o que ficou de fora. */
export function StoryTasks({ spec, story }: StoryPartProps) {
  return (
    <ItemCard>
      <ItemCardSection title="Tarefas da história">
        <ul aria-label="Tarefas da história" className={styles.list}>
          {story.tasks.map((task) => <TaskLine key={task.id} spec={spec} task={task} />)}
        </ul>
      </ItemCardSection>
    </ItemCard>
  );
}

function DecisionLine({ decision }: { decision: StoryDecision }) {
  const details = [formatDateTime(decision.at), ORIGINS[decision.origin]].filter(Boolean);
  return (
    <li>
      <span className={card.logLine}>
        <b className={styles.result}>{RESULTS[decision.result]}</b>
        <span>{details.join(' · ')}</span>
      </span>
      {decision.words ? <span>{decision.words}</span> : null}
      {decision.tasks.length > 0 ? <span className={card.logFaint}>{`Tarefas reabertas: ${decision.tasks.join(', ')}`}</span> : null}
    </li>
  );
}

/** Aba Condução: o estado e as decisões, da mais nova para a mais antiga. */
export function StoryHistory({ story }: { story: StoryDetail }) {
  return (
    <ItemCard>
      <ItemCardSection title="Estado">
        <div className={styles.taskHead}>
          <StoryBadge state={story.state} />
          {story.current ? <span className={styles.muted}>história da vez</span> : null}
        </div>
      </ItemCardSection>
      <ItemCardSection title="Decisões">
        {story.decisions.length === 0 ? (
          <p className={styles.muted}>Sem decisão ainda.</p>
        ) : (
          <ol aria-label="Decisões da história" className={card.logList}>
            {[...story.decisions].reverse().map((decision) => <DecisionLine key={`${decision.at}-${decision.result}`} decision={decision} />)}
          </ol>
        )}
      </ItemCardSection>
    </ItemCard>
  );
}
