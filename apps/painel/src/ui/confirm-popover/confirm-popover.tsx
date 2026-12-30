import { useEffect, useId, useRef, useState } from 'react';
import type { ComponentPropsWithoutRef } from 'react';
import { Button } from '../button/button';
import { Kbd } from '../kbd/kbd';
import { Popover } from '../popover/popover';
import styles from './confirm-popover.module.css';

export type ConfirmPopoverTone = 'primary' | 'danger' | 'neutral';

export interface ConfirmPopoverProps extends Omit<
  ComponentPropsWithoutRef<'div'>,
  'title' | 'onSubmit' | 'children'
> {
  /** Mostra a caixa; ao abrir, volta o campo ao texto inicial e leva o foco a ele. */
  open: boolean;
  /** Título da caixa, lido como nome acessível. */
  title: string;
  /** Explicação curta, ligada por `aria-describedby`. */
  description: string;
  /** Nome acessível do campo de texto. */
  fieldLabel: string;
  placeholder?: string;
  /** Texto do campo ao abrir. Padrão: vazio. */
  initialText?: string;
  /** Exige texto para confirmar. Padrão: texto opcional. */
  required?: boolean;
  /** Ctrl+Enter (ou ⌘+Enter) confirma, o Enter sozinho quebra a linha, e os botões mostram as teclas. Padrão: desligado. */
  keyHints?: boolean;
  /** Aviso quando falta o texto obrigatório. Padrão: `Obrigatório`. */
  requiredMessage?: string;
  confirmLabel: string;
  /** Padrão: `Cancelar`. */
  cancelLabel?: string;
  /** `danger` pinta o confirmar como recusa. Padrão: `primary`. */
  tone?: ConfirmPopoverTone;
  /** Mostra o botão de confirmar ocupado. */
  loading?: boolean;
  /** Erro de quem confirmou, mostrado abaixo do campo. */
  error?: string;
  /** Chamado com o texto sem espaços nas pontas. */
  onConfirm: (text: string) => void;
  /** Chamado no botão Cancelar e no Esc; o Esc não sobe para o que está atrás. */
  onCancel: () => void;
}

/** Caixa ancorada com um campo de texto, variante do `ConfirmDialog` da Vega para o rodapé. */
export function ConfirmPopover({
  open,
  title,
  description,
  fieldLabel,
  placeholder,
  initialText = '',
  required = false,
  keyHints = false,
  requiredMessage = 'Obrigatório',
  confirmLabel,
  cancelLabel = 'Cancelar',
  tone = 'primary',
  loading = false,
  error,
  onConfirm,
  onCancel,
  className,
  ...rest
}: ConfirmPopoverProps) {
  const base = useId();
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState('');
  const [missing, setMissing] = useState(false);

  useEffect(() => {
    if (!open) return;
    setText(initialText);
    setMissing(false);
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    fieldRef.current?.focus();
    return () => previous?.focus();
  }, [open]);

  function confirm() {
    const value = text.trim();
    if (required && value === '') {
      setMissing(true);
      fieldRef.current?.focus();
      return;
    }
    onConfirm(value);
  }

  if (!open) return null;

  const message = missing ? requiredMessage : error;

  return (
    <Popover
      {...rest}
      open
      label={title}
      onClose={onCancel}
      closeOnOutside={false}
      aria-describedby={`${base}-desc`}
      className={[styles.root, className].filter(Boolean).join(' ')}
    >
      <h3 className={styles.title}>
        {title}
      </h3>
      <p id={`${base}-desc`} className={styles.description}>
        {description}
      </p>
      <textarea
        ref={fieldRef}
        className={styles.field}
        aria-label={fieldLabel}
        placeholder={placeholder}
        value={text}
        onInput={(event) => {
          setText(event.currentTarget.value);
          setMissing(false);
        }}
        aria-required={required || undefined}
        onKeyDown={(event) => {
          if (!keyHints || event.key !== 'Enter' || event.nativeEvent.isComposing) return;
          if (!event.ctrlKey && !event.metaKey) return;
          event.preventDefault();
          if (!loading) confirm();
        }}
        aria-invalid={missing || undefined}
        aria-describedby={message ? `${base}-msg` : undefined}
      />
      {message ? (
        <p id={`${base}-msg`} role="alert" className={styles.message}>
          {message}
        </p>
      ) : null}
      <div className={styles.actions}>
        <Button variant="ghost" onClick={onCancel}>
          {cancelLabel}
          {keyHints ? <Kbd aria-hidden="true" className={styles.key}>Esc</Kbd> : null}
        </Button>
        <Button
          variant={tone === 'primary' ? 'primary' : 'secondary'}
          className={tone === 'danger' ? styles.danger : undefined}
          loading={loading}
          onClick={confirm}
        >
          {confirmLabel}
          {keyHints ? <Kbd aria-hidden="true" className={styles.key}>Ctrl+Enter</Kbd> : null}
        </Button>
      </div>
    </Popover>
  );
}
