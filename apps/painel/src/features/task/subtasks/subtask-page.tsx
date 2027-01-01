import { useResource, type Subtask, type TaskDetail } from '../../../shared/api';
import { ItemCard, ItemCardSection } from '../../../shared/item-page/item-card';
import { ItemHeader } from '../../../shared/item-page/item-header';
import card from '../../../shared/item-page/item-page.module.css';
import { TaskLine } from '../../../shared/item-page/spec-line';
import { Markdown } from '../../../shared/markdown';
import page from '../../../shared/page.module.css';
import { onLinkClick } from '../../../shared/router';
import { taskPath } from '../../../shared/work-address';
import { CodeBlock } from '../../../ui/code-block/code-block';
import { EmptyState } from '../../../ui/empty-state/empty-state';
import { ErrorState } from '../../../ui/error-state/error-state';
import { LoadingState } from '../../../ui/loading-state/loading-state';
import styles from './subtask-page.module.css';
import { NO_DELIVERY, NO_DESCRIPTION, ResultLine } from './subtask-result';

const LATER_DELIVERY = 'A entrega é registrada na conclusão da subtarefa.';
const CLOSED: ReadonlyArray<Subtask['status']> = ['done', 'cancelled'];

interface SubtaskPageProps {
  /** Nula na subtarefa da tarefa avulsa. */
  spec: string | null;
  task: string;
  subtask: string;
  version: number;
}

/** Página da subtarefa: só leitura, com o que ela é, como está e o que entregou. */
export function SubtaskPage({ spec, task, subtask, version }: SubtaskPageProps) {
  const address = spec === null ? encodeURIComponent(task) : `${encodeURIComponent(spec)}/${encodeURIComponent(task)}`;
  const resource = useResource<TaskDetail>(`/api/tarefas/${address}`, version);

  if (resource.kind === 'loading') return <LoadingState label={`Carregando ${subtask}`} rows={8} />;
  if (resource.kind === 'error') return <ErrorState title={`Não foi possível abrir ${subtask}`} description={resource.message} retryLabel="Tentar de novo" onRetry={resource.retry} />;

  const taskHref = taskPath(spec ?? task, task);
  const found = resource.data.subtasks?.items.find(({ id }) => id === subtask);
  if (!found) return <MissingSubtask task={task} subtask={subtask} href={taskHref} />;

  return (
    <div className={page.stack}>
      <ItemHeader level="subtask" id={found.id} status={found.status} title={found.title} lead={found.description.replace(/`/g, '') || NO_DESCRIPTION} archived={resource.data.archived}>
        <TaskLine task={task} href={taskHref} title={resource.data.state.title} />
      </ItemHeader>
      <ItemCard>
        <Steps steps={found.steps} />
        <Proof subtask={found} />
        <Delivery subtask={found} />
      </ItemCard>
    </div>
  );
}

function MissingSubtask({ task, subtask, href }: { task: string; subtask: string; href: string }) {
  return <EmptyState title="Esta subtarefa não existe" description={`A ${task} não tem a ${subtask}.`} action={<a href={href} onClick={onLinkClick}>{`Abrir a ${task}`}</a>} />;
}

function Steps({ steps }: { steps: string[] }) {
  return (
    <ItemCardSection title="Passos" headingId="passos">
      {steps.length === 0 ? (
        <p className={card.muted}>Nenhum passo registrado.</p>
      ) : (
        <ol className={styles.steps}>
          {steps.map((step, index) => (
            <li key={index}>
              <Markdown source={step} prefix={`passo-${String(index + 1)}-`} />
            </li>
          ))}
        </ol>
      )}
    </ItemCardSection>
  );
}

function Proof({ subtask }: { subtask: Subtask }) {
  return (
    <ItemCardSection title="Prova e resultados" headingId="prova">
      <p className={styles.line}>{subtask.kind === 'teste' ? 'Teste' : 'Prova sem teste'}</p>
      <CodeBlock code={subtask.command} wrap copyLabel="Copiar o comando da prova" />
      {subtask.reason ? <p className={card.muted}>{`Sem teste: ${subtask.reason}`}</p> : null}
      <ResultLine subtask={subtask} empty="Ainda sem resultado." />
    </ItemCardSection>
  );
}

function Delivery({ subtask }: { subtask: Subtask }) {
  const absent = CLOSED.includes(subtask.status) ? NO_DELIVERY : LATER_DELIVERY;
  return (
    <ItemCardSection title="Entrega" headingId="entrega">
      {subtask.delivery ? <p className={styles.line}>{subtask.delivery}</p> : <p className={card.muted}>{absent}</p>}
    </ItemCardSection>
  );
}
