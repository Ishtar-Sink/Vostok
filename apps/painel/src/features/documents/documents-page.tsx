import { fileUrl, formatDate, useResource, type DocumentGroup } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { Badge } from '../../ui/badge/badge';
import { LevelChip } from '../../shared/work-item/level-chip';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { DataTable } from '../../ui/data-table/data-table';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import styles from './documents-page.module.css';

const DOC_LABELS: Record<string, string> = { executivo: 'Executivo', tecnico: 'Técnico', evidencias: 'Evidências' };

export function DocumentsPage({ version }: { version: number }) {
  const groups = useResource<DocumentGroup[]>('/api/documentos', version);
  if (groups.kind === 'loading') return <LoadingState label="Carregando os documentos" rows={6} />;
  if (groups.kind === 'error') return <ErrorState title="Não foi possível ler os documentos" description={groups.message} retryLabel="Tentar de novo" onRetry={groups.retry} />;

  return (
    <>
      <PageHeader title="Documentos finais" subtitle="Executivo, técnico e evidências de cada spec finalizada, como foram gerados." />
      <DataTable
        caption="Documentos finais"
        rows={groups.data}
        rowKey={(row) => row.meta.id}
        empty={<EmptyState title="Nenhuma spec finalizada" description="Os documentos aparecem aqui quando uma spec é finalizada e arquivada." />}
        columns={[
          {
            id: 'spec',
            header: 'Spec',
            primary: true,
            width: '200px',
            cell: (row) => (
              <span className={styles.item}>
                <LevelChip level="spec" />
                <a href={`/specs/${row.meta.id}`} onClick={onLinkClick} className={styles.id}>{row.meta.id}</a>
              </span>
            ),
          },
          { id: 'title', header: 'Título', cell: (row) => row.meta.title },
          { id: 'status', header: 'Status', width: '150px', cell: (row) => <StatusBadge status={row.meta.status} /> },
          {
            id: 'docs',
            header: 'Documentos',
            width: '320px',
            cell: (row) => (
              <span className={styles.docs}>
                {row.docs.map((doc) => (
                  <a key={doc.path} href={fileUrl(doc.path)} target="_blank" rel="noreferrer" className={styles.doc}>
                    <Badge tone="neutral">{DOC_LABELS[doc.name] ?? doc.name}</Badge>
                  </a>
                ))}
              </span>
            ),
          },
          { id: 'updated', header: 'Finalizada', width: '120px', align: 'end', cell: (row) => formatDate(row.meta.updated_at) },
        ]}
      />
    </>
  );
}
