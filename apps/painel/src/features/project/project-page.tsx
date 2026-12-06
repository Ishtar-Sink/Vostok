import { BackLink } from '../../shared/back-link';
import { formatDate, useResource, type ProjectAutonomy, type ProjectDetail, type ProjectWave } from '../../shared/api';
import { LoopsPanel } from '../../shared/loops-panel';
import { Markdown } from '../../shared/markdown';
import { onLinkClick } from '../../shared/router';
import { statusLabel, statusTone } from '../../shared/status';
import { Badge } from '../../ui/badge/badge';
import { DataTable, PrimaryCell, ProgressCell } from '../../ui/data-table/data-table';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { byStatusText, projectStatusLabel, projectStatusTone } from '../projects/project-status';
import page from '../../shared/page.module.css';
import styles from './project-page.module.css';

const NOT_FOUND = 'Não encontrado.';

export function ProjectPage({ id, version }: { id: string; version: number }) {
  const project = useResource<ProjectDetail>(`/api/projetos/${encodeURIComponent(id)}`, version);
  if (project.kind === 'loading') return <LoadingState label="Carregando o projeto" rows={8} />;
  if (project.kind === 'error') {
    return project.message === NOT_FOUND ? (
      <div className={page.stack}>
        <BackLink fallback="/projetos" label="Projetos" />
        <ErrorState title="Projeto não encontrado" description={`Nenhum projeto ${id} neste harness.`} />
      </div>
    ) : (
      <ErrorState title="Não foi possível ler o projeto" description={project.message} retryLabel="Tentar de novo" onRetry={project.retry} />
    );
  }

  const { meta, children, loops } = project.data;
  return (
    <div className={page.stack}>
      <PageHeader
        back={<BackLink fallback="/projetos" label="Projetos" />}
        eyebrow={meta.id}
        title={meta.title}
        actions={<Badge tone={projectStatusTone(meta.status)}>{projectStatusLabel(meta.status)}</Badge>}
      />
      <div className={page.docLayout}>
        <div className={page.docMain}>
          <section aria-labelledby="projeto-brief" className={page.section}>
            <h2 id="projeto-brief" className={page.sectionTitle}>Brief</h2>
            <article>
              <Markdown source={project.data.brief} untrusted />
            </article>
          </section>
          <section aria-labelledby="projeto-filhas" className={page.section}>
            <h2 id="projeto-filhas" className={page.sectionTitle}>Specs filhas</h2>
            {children.length === 0 ? (
              <p className={styles.note}>Nenhuma spec filha ainda.</p>
            ) : (
              <DataTable
                caption="Specs filhas"
                rows={children}
                rowKey={(row) => row.id}
                rowHref={(row) => `/specs/${row.id}`}
                columns={[
                  { id: 'spec', header: 'Spec', primary: true, cell: (row) => <PrimaryCell id={row.id} title={row.title} href={`/specs/${row.id}`} onClick={onLinkClick} /> },
                  { id: 'status', header: 'Status', width: '150px', cell: (row) => <Badge tone={statusTone(row.status)}>{statusLabel(row.status)}</Badge> },
                  { id: 'progress', header: 'Tarefas', width: '150px', cell: (row) => <ProgressCell done={row.tasks_done} total={row.tasks_total} /> },
                ]}
              />
            )}
          </section>
          {(project.data.cancelled ?? []).length > 0 ? (
            <section aria-labelledby="projeto-canceladas" className={page.section}>
              <h2 id="projeto-canceladas" className={page.sectionTitle}>Canceladas</h2>
              <DataTable
                caption="Canceladas"
                rows={project.data.cancelled ?? []}
                rowKey={(row) => row.id}
                rowHref={(row) => `/specs/${row.id}`}
                columns={[
                  { id: 'spec', header: 'Spec', primary: true, cell: (row) => <PrimaryCell id={row.id} title={row.title} href={`/specs/${row.id}`} onClick={onLinkClick} /> },
                  { id: 'reason', header: 'Motivo', cell: (row) => row.reason || '—' },
                ]}
              />
            </section>
          ) : null}
        </div>
        <aside className={page.docAside}>
          <section aria-labelledby="projeto-andamento">
            <p id="projeto-andamento" className={page.asideTitle}>Andamento</p>
            <ProgressCell done={project.data.tasks_done} total={project.data.tasks_total} />
            <p className={styles.note}>{byStatusText(project.data.by_status)}</p>
          </section>
          <WavesSection waves={project.data.waves} />
          <section aria-labelledby="projeto-pendencias">
            <p id="projeto-pendencias" className={page.asideTitle}>Pendências</p>
            {project.data.pendencies.length === 0 ? (
              <p className={styles.note}>Nenhuma pendência aberta.</p>
            ) : (
              <ul className={styles.pendencies}>
                {project.data.pendencies.map((item) => <li key={item}>{item}</li>)}
              </ul>
            )}
          </section>
          <AutonomySection autonomy={project.data.autonomy} />
          <LoopsPanel loops={loops} spec={meta.id} linkTasks={false} />
        </aside>
      </div>
    </div>
  );
}

function WavesSection({ waves }: { waves: ProjectWave[] }) {
  return (
    <section aria-labelledby="projeto-ordem">
      <p id="projeto-ordem" className={page.asideTitle}>Ordem das specs</p>
      {waves.length === 0 ? (
        <p className={styles.note}>Nenhuma spec proposta na decomposição.</p>
      ) : (
        <ol aria-label="Ordem das specs" className={styles.waves}>
          {waves.map((wave) => (
            <li key={wave.wave}>
              <span className={styles.waveTitle}>{`Onda ${wave.wave}`}</span>
              <ul className={styles.waveSpecs}>
                {wave.specs.map((item) => (
                  <li key={item.proposed}>
                    <span className={styles.proposed}>{item.proposed}</span>
                    <span className={styles.waveName}>{item.title}</span>
                    {item.spec ? <a href={`/specs/${item.spec}`} onClick={onLinkClick} className={page.link}>{item.spec}</a> : <span className={styles.note}>sem spec criada</span>}
                    {item.status ? <Badge tone={statusTone(item.status)}>{statusLabel(item.status)}</Badge> : null}
                  </li>
                ))}
              </ul>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

function AutonomySection({ autonomy }: { autonomy: ProjectAutonomy | null }) {
  return (
    <section aria-labelledby="projeto-aval">
      <p id="projeto-aval" className={page.asideTitle}>Aval</p>
      {autonomy === null ? (
        <p className={styles.note}>Sem aval do projeto.</p>
      ) : (
        <div className={styles.aval}>
          {autonomy.revogado ? <Badge tone="neutral">Aval revogado</Badge> : <span className={styles.avalTitle}>{`Aval até ${autonomy.ate}`}</span>}
          <span className={styles.note}>{autonomy.revogado ? `revogado em ${formatDate(autonomy.revogado)}` : `desde ${autonomy.desde} · ${formatDate(autonomy.data)}`}</span>
          {autonomy.motivo ? <span className={styles.note}>{autonomy.motivo}</span> : null}
        </div>
      )}
    </section>
  );
}
