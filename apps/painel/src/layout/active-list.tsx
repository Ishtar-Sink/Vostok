import { useMemo } from 'react';
import type { OpenSpec } from '../shared/api';
import { onLinkClick } from '../shared/router';
import { SeeAllLink } from '../shared/see-all-link';
import { workHref } from '../shared/work-address';
import { ACTIVE_LIMIT, activeSpecs } from './active-specs';
import styles from './sidebar.module.css';

export interface ActiveListProps {
  specs: readonly OpenSpec[];
  /** ID da spec da página, marcada na lista. */
  current?: string;
  /** Mostra o título "Em andamento" acima da lista; a gaveta já tem o título dela. Padrão: `true`. */
  heading?: boolean;
}

/** Lista "Em andamento": as specs mais urgentes, com o link para o Trabalho quando passam do limite. */
export function ActiveList({ specs, current, heading = true }: ActiveListProps) {
  const active = useMemo(() => activeSpecs(specs), [specs]);
  return (
    <>
      {heading ? (
        <div className={styles.treeHead}>
          <span className={styles.treeEyebrow}>Em andamento</span>
        </div>
      ) : null}
      {active.length === 0 ? (
        <p className={styles.activeEmpty}>Nenhuma spec em andamento.</p>
      ) : (
        <nav aria-label="Em andamento">
          <ul className={styles.activeList}>
            {active.slice(0, ACTIVE_LIMIT).map((item) => (
              <li key={item.id}>
                <a href={item.href} className={styles.activeLink} aria-current={item.id === current ? 'true' : undefined} onClick={onLinkClick}>
                  <span className={styles.treeLine1}>
                    <span className={styles.treeId}>{item.id}</span>
                    <span className={styles.treeSpacer} />
                    <span className={styles.activePending} data-urgency={item.urgency}>
                      {item.pending}
                    </span>
                  </span>
                  <span className={styles.treeTitle}>{item.title}</span>
                </a>
              </li>
            ))}
          </ul>
          {active.length > ACTIVE_LIMIT ? (
            <div className={styles.activeMore}>
              <SeeAllLink href={workHref({ state: 'andamento' })} count={active.length} block />
            </div>
          ) : null}
        </nav>
      )}
    </>
  );
}
