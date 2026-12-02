import { useId } from 'react';
import { Checkbox } from '../../ui/checkbox/checkbox';
import { NumberField } from '../../ui/number-field/number-field';
import { EXTERNAL_EFFECTS, MAX_DECISIONS, REVIEWERS, type DraftValue, type SettingKey } from './settings-fields';
import styles from './settings-page.module.css';

export interface AutonomySettingsProps {
  values: Record<SettingKey, DraftValue>;
  errors: Partial<Record<string, string>>;
  onChange: (key: SettingKey, value: DraftValue) => void;
}

function ReviewerSetting({ value, error, onChange }: {
  value: string;
  error?: string;
  onChange: (value: string) => void;
}) {
  const base = useId();
  const helpId = `${base}-help`;
  const errorId = `${base}-error`;
  return (
    <fieldset className={styles.checks} aria-describedby={error ? `${helpId} ${errorId}` : helpId}>
      <legend>Quem confere as evidências</legend>
      <p id={helpId}>Vale só sob o aval da spec; fora dele, a conferência é sempre sua.</p>
      <div className={styles.radios}>
        {REVIEWERS.map((option) => (
          <label key={option.value} className={styles.radio}>
            <input
              type="radio"
              name={`${base}-reviewer`}
              value={option.value}
              checked={value === option.value}
              aria-labelledby={`${base}-${option.value}-label`}
              aria-describedby={`${base}-${option.value}`}
              aria-invalid={error ? true : undefined}
              onChange={() => onChange(option.value)}
            />
            <span>
              <span id={`${base}-${option.value}-label`}>{option.label}</span>
              <small id={`${base}-${option.value}`}>{option.help}</small>
            </span>
          </label>
        ))}
      </div>
      {error ? <p id={errorId} className={styles.error}>{error}</p> : null}
    </fieldset>
  );
}

function EffectsSetting({ selected, error, onChange }: {
  selected: string[];
  error?: string;
  onChange: (value: string[]) => void;
}) {
  const base = useId();
  const helpId = `${base}-help`;
  const errorId = `${base}-error`;
  return (
    <fieldset className={styles.checks} aria-describedby={error ? `${helpId} ${errorId}` : helpId}>
      <legend>Efeitos externos autorizados</legend>
      <p id={helpId}>Desligados, o agente para e pergunta antes de agir fora do projeto.</p>
      <div className={styles.checkGrid}>
        {EXTERNAL_EFFECTS.map((option) => (
          <Checkbox
            key={option.value}
            label={option.label}
            help={option.help}
            checked={selected.includes(option.value)}
            onChange={(checked) =>
              onChange(
                EXTERNAL_EFFECTS.map((item) => item.value).filter((value) =>
                  value === option.value ? checked : selected.includes(value),
                ),
              )
            }
          />
        ))}
      </div>
      {selected.length > 0 ? (
        <p className={styles.warning}>Os efeitos marcados agem fora do projeto sem perguntar.</p>
      ) : null}
      {error ? <p id={errorId} className={styles.error}>{error}</p> : null}
    </fieldset>
  );
}

export function AutonomySettings({ values, errors, onChange }: AutonomySettingsProps) {
  return (
    <div className={styles.fields}>
      <div className={styles.wide}>
        <ReviewerSetting
          value={values['autonomy.evidence_review'] as string}
          error={errors['autonomy.evidence_review']}
          onChange={(next) => onChange('autonomy.evidence_review', next)}
        />
      </div>
      <NumberField
        label={MAX_DECISIONS.label}
        help={MAX_DECISIONS.help}
        unit={MAX_DECISIONS.unit}
        min={MAX_DECISIONS.min}
        max={MAX_DECISIONS.max}
        value={values['autonomy.max_decisions'] as number | null}
        error={errors['autonomy.max_decisions']}
        onChange={(next) => onChange('autonomy.max_decisions', next)}
      />
      <div className={styles.wide}>
        <EffectsSetting
          selected={values['autonomy.external_effects'] as string[]}
          error={errors['autonomy.external_effects']}
          onChange={(next) => onChange('autonomy.external_effects', next)}
        />
      </div>
    </div>
  );
}
