import type { EvidenceReview } from '../../../shared/api';
import type { MachineItem, MachineVerdict } from '../../../shared/review-queue-api';
import { Callout } from '../../../ui/callout/callout';
import { CheckList, type CheckItem } from '../../../ui/check-list/check-list';
import styles from './evidence-review.module.css';

const TITLE = 'O que a máquina comparou';
const MACHINE_ORIGIN = 'oraculo';

/** A aprovada só pela máquina, a que voltou a conferir porque o arquivo mudou, ou a recusada que não reabriu a tarefa concluída. */
export function isUnseen(review?: EvidenceReview, taskStatus?: string): boolean {
  if (review?.status === 'recusada') return taskStatus === 'done';
  if (review?.status === 'a conferir') return true;
  return review?.status === 'conferida' && review.origin === MACHINE_ORIGIN;
}

function checkOf({ campo, texto, passou, linha }: MachineItem, index: number): CheckItem {
  const found = linha === null ? 'não apareceu' : `apareceu na linha ${linha}`;
  return { id: String(index), label: texto, result: `${campo}: ${found}`, tone: passou ? 'good' : 'bad' };
}

function Items({ items }: { items: MachineItem[] }) {
  return (
    <>
      <CheckList label={TITLE} items={items.map(checkOf)} />
      <p className={styles.legend}>Textos procurados no texto da tela gravado junto do print.</p>
    </>
  );
}

function Body({ verdict }: { verdict: MachineVerdict | null }) {
  if (!verdict) {
    return <p className={styles.note}>A evidência mudou depois da conferência da máquina, ou o registro dela não está disponível: confira pela imagem.</p>;
  }
  if (verdict.resultado === 'humano') return <p className={styles.note}>A máquina não decidiu esta evidência: confira pela imagem.</p>;
  const items = verdict.itens.length > 0 ? <Items items={verdict.itens} /> : null;
  if (verdict.resultado === 'reprovou') {
    return (
      <>
        <Callout tone="warning">Refeita, a comparação reprovou este print: confira com atenção antes de aceitar.</Callout>
        {items}
      </>
    );
  }
  return items ?? <p className={styles.note}>A máquina não registrou textos comparados.</p>;
}

export function MachineVerdictBlock({ verdict }: { verdict: MachineVerdict | null }) {
  return (
    <section className={styles.block}>
      <h3>{TITLE}</h3>
      <Body verdict={verdict} />
    </section>
  );
}
