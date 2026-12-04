import type { ReactNode } from 'react';
import type { AllSettings, Resource } from '../../../shared/api';
import { onLinkClick } from '../../../shared/router';
import { ErrorState } from '../../../ui/error-state/error-state';
import { LoadingState } from '../../../ui/loading-state/loading-state';
import { PageHeader } from '../../../ui/page-header/page-header';
import { PILOT_NAMES } from './pilot-data';
import styles from './pilots.module.css';

export function PilotShell({ pilot, resource, children }: { pilot: 1 | 2 | 3; resource: Resource<AllSettings>; children: (data: AllSettings) => ReactNode }) {
  return (
    <div className={styles.page}>
      <PageHeader title="Configurações" subtitle={`Piloto ${pilot}: ${PILOT_NAMES[pilot]}`} />
      <p role="note" className={styles.note}>
        Piloto de exibição: as mudanças feitas aqui não são gravadas. Escolha um dos três pilotos para a tela final.
      </p>
      <nav aria-label="Pilotos" className={styles.switcher}>
        {([1, 2, 3] as const).map((number) => (
          <a key={number} href={`/configuracoes/pilotos/${number}`} onClick={onLinkClick} aria-current={number === pilot ? 'page' : undefined}>
            Piloto {number}
          </a>
        ))}
      </nav>
      {resource.kind === 'loading' ? <LoadingState label="Carregando as configurações" rows={8} /> : null}
      {resource.kind === 'error' ? (
        <ErrorState title="Não foi possível ler as configurações" description={resource.message} retryLabel="Tentar de novo" onRetry={resource.retry} />
      ) : null}
      {resource.kind === 'ready' ? children(resource.data) : null}
    </div>
  );
}
