import { useId } from 'react';
import styles from './segmented-field.module.css';
import type { SegmentedFieldProps as BaseProps, SegmentedTone } from './segmented-field.types';

export type { SegmentedOption, SegmentedTone } from './segmented-field.types';

/** Os tipos do campo ficam em `segmented-field.types.ts`; a prop `hideLabel` entra aqui. */
export type SegmentedFieldProps = BaseProps & {
  /** Esconde o rótulo na tela e o mantém para o leitor de tela. */
  hideLabel?: boolean;
};

const TONE_CLASS: Record<SegmentedTone, string> = {
  neutral: 'toneNeutral',
  success: 'toneSuccess',
  danger: 'toneDanger',
};

export function SegmentedField({
  label,
  hideLabel = false,
  options,
  value,
  onChange,
  onBlur,
  name,
  error,
  help,
  className,
  style,
  'aria-describedby': describedByProp,
  ...rest
}: SegmentedFieldProps) {
  const generated = useId();
  const group = name ?? generated;
  const helpId = `${generated}-help`;
  const errorId = `${generated}-error`;
  const describedBy = [describedByProp, help ? helpId : null, error ? errorId : null]
    .filter(Boolean)
    .join(' ');
  return (
    <fieldset
      {...rest}
      className={[styles.root, className].filter(Boolean).join(' ')}
      style={style}
      aria-describedby={describedBy || undefined}
    >
      <legend className={[styles.legend, hideLabel ? styles.labelHidden : null].filter(Boolean).join(' ')}>{label}</legend>
      <div role="radiogroup" aria-label={label} className={styles.group}>
        {options.map((option) => (
          <label key={option.value} className={styles.segment}>
            <input
              type="radio"
              name={group}
              value={option.value}
              checked={option.value === value}
              className={styles.input}
              onChange={() => {
                onChange(option.value);
              }}
              onBlur={onBlur}
            />
            <span
              className={[styles.text, option.tone ? styles[TONE_CLASS[option.tone]] : null]
                .filter(Boolean)
                .join(' ')}
            >
              {option.label}
            </span>
          </label>
        ))}
      </div>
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
    </fieldset>
  );
}
