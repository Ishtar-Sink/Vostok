import { ItemCardSection } from '../../shared/item-page/item-card';
import type { StoryDecided, StoryDetail } from '../../shared/story-api';
import { CopyButton } from '../../ui/copy-button/copy-button';
import styles from './story-page.module.css';

interface StoryContinueProps {
  story: StoryDetail;
  /** A resposta da decisão recém-gravada; `null` quando ela já estava gravada ao abrir a página. */
  result: StoryDecided | null;
}

function resultLines({ story, result }: StoryContinueProps): string[] {
  const { state, decisions } = result ?? story;
  if (state === 'rejected') {
    const reopened = result?.reopened ?? decisions.at(-1)?.tasks ?? [];
    return ['Recusa gravada.', ...(reopened.length > 0 ? [`Tarefas reabertas: ${reopened.join(', ')}`] : [])];
  }
  const released = result?.released ?? [];
  return [
    'Aceite gravado.',
    ...(released.length > 0 ? [`${released.length === 1 ? 'Liberada' : 'Liberadas'}: ${released.join(', ')}`] : []),
    ...(result?.spec_status === 'implemented' ? ['A spec foi concluída.'] : []),
  ];
}

/** O que a decisão mudou e a frase que retoma a condução. */
export function StoryContinue(props: StoryContinueProps) {
  const phrase = (props.result ?? props.story).resume_phrase;
  return (
    <ItemCardSection title="Continue no chat">
      <div role="status">
        {resultLines(props).map((line) => <p key={line} className={styles.line}>{line}</p>)}
      </div>
      {phrase ? (
        <p className={[styles.line, styles.phrase].join(' ')}>
          <code>{phrase}</code>
          <CopyButton text={phrase} label="Copiar a frase para continuar" />
        </p>
      ) : null}
    </ItemCardSection>
  );
}
