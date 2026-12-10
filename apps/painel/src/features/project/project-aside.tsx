import { formatDate, type ProjectAutonomy, type ProjectDetail, type ProjectWave } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { statusLabel, statusTone } from '../../shared/status';
import { Badge } from '../../ui/badge/badge';
import page from '../../shared/page.module.css';
import { FactGrid } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import styles from './project-page.module.css';

export function WavesSection({ waves }: { waves: ProjectWave[] }) {
  return (
    <>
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
    </>
  );
}

export function PendenciesSection({ items }: { items: string[] }) {
  if (items.length === 0) return <p className={styles.note}>Nenhuma pendência aberta.</p>;
  return (
    <ul className={styles.pendencies}>
      {items.map((item) => <li key={item}>{item}</li>)}
    </ul>
  );
}

export function AutonomySection({ autonomy }: { autonomy: ProjectAutonomy | null }) {
  return (
    <>
      {autonomy === null ? (
        <p className={styles.note}>Sem aval do projeto.</p>
      ) : (
        <div className={styles.aval}>
          {autonomy.revogado ? <Badge tone="neutral">Aval revogado</Badge> : <span className={styles.avalTitle}>{`Aval até ${autonomy.ate}`}</span>}
          <span className={styles.note}>{autonomy.revogado ? `revogado em ${formatDate(autonomy.revogado)}` : `desde ${autonomy.desde} · ${formatDate(autonomy.data)}`}</span>
          {autonomy.motivo ? <span className={styles.note}>{autonomy.motivo}</span> : null}
        </div>
      )}
    </>
  );
}

export function ProjectFiles({ meta, path }: { meta: ProjectDetail['meta']; path: string }) {
  return (
    <>
      <FactGrid facts={[['Criado', formatDate(meta.created_at)], ['Pesquisa', `${meta.research || '—'}${meta.research_reason ? ` · ${meta.research_reason}` : ''}`]]} />
      <p className={card.path}>{path}</p>
    </>
  );
}
