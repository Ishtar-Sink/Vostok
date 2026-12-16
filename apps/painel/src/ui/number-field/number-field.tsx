import { useId } from 'react';
import type { ComponentPropsWithoutRef } from 'react';
import { Button } from '../button/button';
import styles from './number-field.module.css';

export interface NumberFieldProps extends Omit<
  ComponentPropsWithoutRef<'div'>,
  'onChange' | 'children'
> {
  /** Nome do campo, lido como nome acessível. */
  label: string;
  /** Esconde o rótulo na tela e o mantém para o leitor de tela. */
  hideLabel?: boolean;
  /** Explicação curta, ligada por `aria-describedby`. */
  help?: string;
  /** Valor atual; `null` deixa o campo vazio. */
  value: number | null;
  /** Unidade mostrada ao lado do número. */
  unit?: string;
  /** Limite inferior repassado ao campo; o componente não corrige o valor. */
  min?: number;
  /** Limite superior repassado ao campo; o componente não corrige o valor. */
  max?: number;
  /** Mostra os botões de diminuir e aumentar, que somam este passo ao valor, dentro de min e max. */
  step?: number;
  /** Mensagem de erro, vinda de fora; marca o campo como inválido. */
  error?: string;
  /** Recebe o número digitado, ou `null` com o campo vazio ou sem número. */
  onChange: (value: number | null) => void;
}

function parse(raw: string): number | null {
  if (raw.trim() === '' || Number.isNaN(Number(raw))) return null;
  return Number(raw);
}

function clamp(value: number, min?: number, max?: number): number {
  return Math.min(max ?? Infinity, Math.max(min ?? -Infinity, value));
}

export function NumberField({
  label,
  hideLabel = false,
  help,
  value,
  unit,
  min,
  max,
  step,
  error,
  onChange,
  className,
  ...rest
}: NumberFieldProps) {
  const base = useId();
  const inputId = `${base}-input`;
  const unitId = `${base}-unit`;
  const helpId = `${base}-help`;
  const errorId = `${base}-error`;
  const describedBy = [unit ? unitId : null, help ? helpId : null, error ? errorId : null]
    .filter(Boolean)
    .join(' ');

  return (
    <div {...rest} className={[styles.root, className].filter(Boolean).join(' ')}>
      <label htmlFor={inputId} className={[styles.label, hideLabel ? styles.labelHidden : null].filter(Boolean).join(' ')}>
        {label}
      </label>
      <span className={styles.row}>
        <input
          id={inputId}
          type="number"
          inputMode="numeric"
          step={step ?? 1}
          min={min}
          max={max}
          className={styles.control}
          value={value ?? ''}
          aria-invalid={error ? true : undefined}
          aria-describedby={describedBy || undefined}
          onInput={(event) => onChange(parse(event.currentTarget.value))}
        />
        {step ? (
          <span className={styles.stepper}>
            <Button
              variant="secondary"
              aria-label={`Diminuir ${label}`}
              disabled={min !== undefined && (value ?? min) <= min}
              onClick={() => onChange(clamp((value ?? min ?? 0) - step, min, max))}
            >
              −
            </Button>
            <Button
              variant="secondary"
              aria-label={`Aumentar ${label}`}
              disabled={max !== undefined && (value ?? 0) >= max}
              onClick={() => onChange(clamp((value ?? min ?? 0) + step, min, max))}
            >
              +
            </Button>
          </span>
        ) : null}
        {unit ? (
          <span id={unitId} className={styles.unit}>
            {unit}
          </span>
        ) : null}
      </span>
      {help ? (
        <p id={helpId} className={styles.help}>
          {help}
        </p>
      ) : null}
      {error ? (
        <p id={errorId} role="alert" className={styles.error}>
          {error}
        </p>
      ) : null}
    </div>
  );
}
