import { useEffect, useState } from 'react';
import { fileUrl, readTextPreview, type TextPreview } from '../../../shared/api';
import { Badge, Button, CodeBlock, ImageViewer, VideoPlayer } from '../../../ui';
import { IMAGE, VIDEO } from '../evidence-list/evidence-items';
import { formatSize, TEXT } from '../evidence-review/evidence-viewer';
import type { ManualAttachment as Attachment } from './manual-api';
import styles from './manual-case.module.css';

const LOG_LINES = 20;
const VERSION_LENGTH = 12;
const ORIGIN = { usuario: 'Usuário', agente: 'Agente' };

interface ContentProps {
  item: Attachment;
  /** Hash do caso: muda com o arquivo, para o conteúdo nunca ser o antigo com o hash do novo. */
  sha256: string;
}

function Download({ item, label }: { item: Attachment; label: string }) {
  return (
    <a className={styles.download} href={fileUrl(item.caminho)} download={item.arquivo}>
      {label}
    </a>
  );
}

function TextContent({ item, sha256 }: ContentProps) {
  const [preview, setPreview] = useState<TextPreview | 'failed' | null>(null);
  useEffect(() => {
    let alive = true;
    readTextPreview(item.caminho).then(
      (value) => alive && setPreview(value),
      () => alive && setPreview('failed'),
    );
    return () => {
      alive = false;
    };
  }, [item.caminho, sha256]);

  if (preview === null) return <p className={styles.note}>Carregando…</p>;
  if (preview === 'failed') return <p className={styles.note}>Não foi possível ler o arquivo.</p>;
  return (
    <>
      <CodeBlock code={preview.text.replace(/\n$/, '')} caption={`Conteúdo de ${item.arquivo}`} copyLabel={`Copiar ${item.arquivo}`} wrap maxLines={LOG_LINES} />
      {preview.total === null ? null : (
        <p className={styles.note}>
          Mostrando o primeiro 1 MB de {formatSize(preview.total)}. <Download item={item} label="Baixar o arquivo inteiro" />
        </p>
      )}
    </>
  );
}

function Content({ item, sha256 }: ContentProps) {
  const { arquivo, caminho, presente } = item;
  if (!presente) return <p className={styles.note}>O arquivo não está mais na pasta do teste.</p>;
  const media = `${fileUrl(caminho)}?v=${sha256.slice(0, VERSION_LENGTH)}`;
  if (IMAGE.test(arquivo)) return <ImageViewer src={media} alt={arquivo} />;
  if (VIDEO.test(arquivo)) return <VideoPlayer src={media} label={`Vídeo ${arquivo}`} />;
  if (TEXT.test(arquivo)) return <TextContent item={item} sha256={sha256} />;
  return <Download item={item} label={`Baixar ${arquivo}`} />;
}

export interface ManualAttachmentProps extends ContentProps {
  /** Sem a função, o anexo não pode ser removido. */
  onRemove?: () => void;
  busy: boolean;
}

/** Um anexo do teste manual, com quem o colocou e o conteúdo já aberto. */
export function ManualAttachment({ item, sha256, onRemove, busy }: ManualAttachmentProps) {
  return (
    <li className={styles.attachment}>
      <div className={styles.head}>
        <h4 className={styles.name}>{item.arquivo}</h4>
        <Badge tone={item.origem === 'agente' ? 'accent' : 'neutral'}>{ORIGIN[item.origem]}</Badge>
        {onRemove ? (
          <Button variant="ghost" className={styles.remove} aria-label={`Remover ${item.arquivo}`} disabled={busy} onClick={onRemove}>
            Remover
          </Button>
        ) : null}
      </div>
      <Content item={item} sha256={sha256} />
    </li>
  );
}
