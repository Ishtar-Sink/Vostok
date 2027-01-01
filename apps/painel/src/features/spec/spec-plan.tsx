import { useResource, type PlanDetail } from '../../shared/api';
import { Markdown } from '../../shared/markdown';
import page from '../../shared/page.module.css';
import { useReferencePopover } from '../../shared/ref-popover';
import type { ReferenceIndex } from '../../shared/references';
import type { StoryDetail } from '../../shared/story-api';
import { Card } from '../../ui/card/card';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { StoryMap } from '../story/story-map';
import { mapFromDetail, mergeMaps, readPlanMap } from '../story/story-map-data';
import styles from './spec-page.module.css';

interface SpecPlanProps {
  id: string;
  version: number;
  references: ReferenceIndex;
  outdated: boolean;
  status: string;
  /** Sem plano aberto, só há o mapa das histórias já criadas. */
  planOpen: boolean;
  stories: StoryDetail[];
}

/** De onde o mapa veio: do plano, das histórias criadas ou dos dois. */
function mapHint(created: boolean, proposed: boolean): string {
  if (!created) return 'proposta do plano';
  return proposed ? 'histórias criadas e propostas' : 'aprovado com o plano';
}

/** Aba Plano: o mapa de histórias e, até a aprovação, o texto do plano. */
export function SpecPlan(props: SpecPlanProps) {
  return props.planOpen ? <OpenPlan {...props} /> : <StoryMap spec={props.id} stories={mapFromDetail(props.stories)} hint={mapHint(true, false)} />;
}

function OpenPlan({ id, version, references, outdated, status, stories: saved }: SpecPlanProps) {
  const plan = useResource<PlanDetail>(`/api/planos/${encodeURIComponent(id)}`, version);
  if (plan.kind === 'loading') return <LoadingState label="Carregando o plano" rows={6} />;
  if (plan.kind === 'error') return <ErrorState title="Nenhum plano aberto" description="O plano só existe entre o planejamento e a aprovação." retryLabel="Tentar de novo" onRetry={plan.retry} />;
  const { stories: proposed, rest } = readPlanMap(plan.data.markdown);
  const stories = mergeMaps(mapFromDetail(saved), proposed);
  return (
    <>
      {stories.length > 0 ? <StoryMap spec={id} stories={stories} hint={mapHint(saved.length > 0, proposed.length > 0)} /> : null}
      <PlanDocument markdown={rest} references={references} outdated={outdated} status={status} />
    </>
  );
}

type PlanDocumentProps = Pick<SpecPlanProps, 'references' | 'outdated' | 'status'> & { markdown: string };

function PlanDocument({ markdown, references, outdated, status }: PlanDocumentProps) {
  const { bind, popover } = useReferencePopover(references);
  return (
    <div className={page.docLayout}>
      <Card as="article" className={page.docMain}>
        <Markdown source={markdown} references={references} bind={bind} />
      </Card>
      <aside className={page.docAside}>
        {outdated ? (
          <>
            <p className={page.asideTitle}>Plano desatualizado</p>
            <p className={styles.note}>
              {status === 'approved'
                ? 'A spec mudou depois deste plano, e ele não cobre a versão aprovada. Um plano novo precisa ser criado.'
                : 'A spec mudou depois deste plano e espera uma nova aprovação. A spec precisa ser aprovada antes de o plano ser refeito.'}
            </p>
          </>
        ) : (
          <>
            <p className={page.asideTitle}>Revisão</p>
            <p className={styles.note}>Aprovar o plano cria e detalha as tarefas. O painel só mostra o plano; a aprovação acontece pelo chat.</p>
          </>
        )}
      </aside>
      {popover}
    </div>
  );
}
