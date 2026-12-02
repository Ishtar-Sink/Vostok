import { useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import {
  EVIDENCE_SETTINGS_URL,
  saveEvidenceSettings,
  useResource,
  type EvidenceSettings as EvidenceSettingsData,
  type SettingsValue,
} from '../../shared/api';
import { Button } from '../../ui/button/button';
import { ConfirmPopover } from '../../ui/confirm-popover/confirm-popover';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { AutonomySettings } from './autonomy-settings';
import { EvidenceSettings } from './evidence-settings';
import {
  EMPTY_DRAFT,
  changePersist,
  changeValue,
  discardGroup,
  hasPending,
  localErrors,
  pendingValues,
  persistOn,
  readValues,
  shownValues,
  type Draft,
} from './settings-draft';
import { ALL_KEYS, groupOf, type DraftValue, type SettingKey, type SettingsGroup } from './settings-fields';
import styles from './settings-page.module.css';
import { useLeaveGuard } from './use-leave-guard';

interface Notice {
  tone: 'success' | 'danger';
  text: string;
  conflict?: boolean;
}

const FIELD_ERROR = 'Corrija os campos marcados.';

type GroupState<T> = Record<SettingsGroup, T>;

function GroupActions({ title, pending, saving, notice, describedBy, onDiscard, onSave, onReload, children }: {
  title?: string;
  pending: boolean;
  saving: boolean;
  notice: Notice | null;
  describedBy?: string;
  onDiscard: () => void;
  onSave: () => void;
  onReload: () => void;
  children?: ReactNode;
}) {
  const suffix = title ? ` ${title}` : '';
  return (
    <div className={styles.actions}>
      <p className={styles.pending}>{pending ? 'Há mudanças não salvas.' : 'Nenhuma mudança.'}</p>
      {notice?.tone === 'success' ? <p role="status" className={styles.saved}>{notice.text}</p> : null}
      {notice?.tone === 'danger' ? (
        <div role="alert" className={styles.alert}>
          <span>{notice.text}</span>
          {notice.conflict ? <Button size="small" onClick={onReload}>Recarregar</Button> : null}
        </div>
      ) : null}
      <Button variant="ghost" disabled={!pending || saving} aria-label={title ? `Descartar${suffix}` : undefined} onClick={onDiscard}>
        Descartar
      </Button>
      <Button
        variant="primary"
        disabled={!pending}
        loading={saving}
        aria-label={title ? `Salvar${suffix}` : undefined}
        aria-describedby={describedBy}
        onClick={onSave}
      >
        Salvar
      </Button>
      {children}
    </div>
  );
}

function withoutKey<T>(record: Record<string, T>, key: string): Record<string, T> {
  const { [key]: _removed, ...rest } = record;
  return rest;
}

function generalMessage(message: string, erros: Record<string, string>): string {
  const extra = Object.entries(erros)
    .filter(([key]) => !(ALL_KEYS as readonly string[]).includes(key))
    .map(([, text]) => text);
  return [message, ...extra].join(' ');
}

export function SettingsPage() {
  const [reload, setReload] = useState(0);
  const resource = useResource<EvidenceSettingsData>(EVIDENCE_SETTINGS_URL, reload);
  const [saved, setSaved] = useState<EvidenceSettingsData | null>(null);
  const [draft, setDraft] = useState<Draft>(EMPTY_DRAFT);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [notices, setNotices] = useState<GroupState<Notice | null>>({ evidencias: null, autonomia: null });
  const [savingGroup, setSavingGroup] = useState<GroupState<boolean>>({ evidencias: false, autonomia: false });
  const leaveRef = useRef<HTMLDivElement>(null);

  const snapshot = saved ?? (resource.kind === 'ready' ? resource.data : null);
  const base = useMemo(() => (snapshot ? readValues(snapshot.valores) : null), [snapshot]);
  const pending = base ? hasPending(base, draft) : false;
  const groupPending: GroupState<boolean> = {
    evidencias: base ? hasPending(base, draft, 'evidencias') : false,
    autonomia: base ? hasPending(base, draft, 'autonomia') : false,
  };
  const guard = useLeaveGuard(pending);

  useEffect(() => {
    if (guard.target !== null) leaveRef.current?.querySelector('button')?.focus();
  }, [guard.target]);

  if (!snapshot || !base) {
    if (resource.kind === 'error') {
      return (
        <ErrorState
          title="Não foi possível ler as configurações"
          description={resource.message}
          retryLabel="Tentar de novo"
          onRetry={resource.retry}
        />
      );
    }
    return <LoadingState label="Carregando as configurações" rows={8} />;
  }

  function setNotice(group: SettingsGroup, notice: Notice | null) {
    setNotices((current) => ({ ...current, [group]: notice }));
  }

  function change(key: SettingKey, value: DraftValue) {
    setDraft(changeValue(draft, key, value));
    setErrors(withoutKey(errors, key));
    const group = groupOf(key);
    if (notices[group]?.tone === 'success') setNotice(group, null);
  }

  function changePersistence(on: boolean) {
    setDraft(changePersist(base!, draft, on));
    setErrors(withoutKey(errors, 'tasks.persist_dir'));
  }

  function discard(group: SettingsGroup) {
    setDraft(discardGroup(draft, group));
    setErrors(Object.fromEntries(Object.entries(errors).filter(([key]) => groupOf(key as SettingKey) !== group)));
    setNotice(group, null);
  }

  async function save(group: SettingsGroup) {
    const local = Object.fromEntries(
      Object.entries(localErrors(base!, draft)).filter(([key]) => groupOf(key as SettingKey) === group),
    ) as Record<string, string>;
    if (Object.keys(local).length > 0) {
      setErrors({ ...errors, ...local });
      setNotice(group, { tone: 'danger', text: FIELD_ERROR });
      return;
    }
    setSavingGroup((current) => ({ ...current, [group]: true }));
    const result = await saveEvidenceSettings(
      pendingValues(base!, draft, group) as Record<string, SettingsValue>,
      snapshot!.arquivos,
    );
    setSavingGroup((current) => ({ ...current, [group]: false }));
    if (result.ok) {
      setSaved(result.data);
      setDraft(discardGroup(draft, group));
      setErrors(Object.fromEntries(Object.entries(errors).filter(([key]) => groupOf(key as SettingKey) !== group)));
      setNotice(group, { tone: 'success', text: 'Configurações salvas' });
    } else if (result.status === 409) {
      setNotice(group, { tone: 'danger', text: result.message, conflict: true });
    } else {
      const erros = result.erros ?? {};
      setErrors({ ...errors, ...erros });
      setNotice(group, { tone: 'danger', text: generalMessage(result.message, erros) });
    }
  }

  function reloadFromDisk() {
    setSaved(null);
    setNotices({ evidencias: null, autonomia: null });
    setReload(reload + 1);
  }

  return (
    <>
      <PageHeader
        eyebrow="Projeto"
        title="Configurações"
        subtitle="As configurações voltam ao painel aos poucos, um grupo por vez. Os valores ficam em vostok/config."
      />
      <section aria-labelledby="grupo-evidencias" className={styles.group}>
        <header className={styles.groupHeader}>
          <h2 id="grupo-evidencias">Evidências</h2>
          <p>Conferência, persistência, documentos e regressão das evidências das tarefas.</p>
        </header>
        <EvidenceSettings
          values={shownValues(base, draft)}
          persist={persistOn(base, draft)}
          errors={errors}
          onChange={change}
          onPersistChange={changePersistence}
        />
        <GroupActions
          pending={groupPending.evidencias}
          saving={savingGroup.evidencias}
          notice={notices.evidencias}
          onDiscard={() => discard('evidencias')}
          onSave={() => void save('evidencias')}
          onReload={reloadFromDisk}
        >
          <div ref={leaveRef}>
            <ConfirmPopover
              open={guard.target !== null}
              className={styles.leave}
              title="Sair sem salvar?"
              description="As mudanças das configurações ainda não foram salvas e vão se perder."
              fieldLabel="Observação"
              confirmLabel="Sair sem salvar"
              cancelLabel="Continuar editando"
              tone="danger"
              onConfirm={guard.leave}
              onCancel={guard.stay}
            />
          </div>
        </GroupActions>
      </section>
      <section aria-labelledby="grupo-autonomia" className={styles.group}>
        <header className={styles.groupHeader}>
          <h2 id="grupo-autonomia">Autonomia</h2>
          <p>
            Quem confere as evidências e o que o agente pode fazer fora do projeto durante a condução autônoma. Valem
            só para a spec com o aval do usuário.
          </p>
        </header>
        <AutonomySettings values={shownValues(base, draft)} errors={errors} onChange={change} />
        <p id="aviso-autonomia" className={styles.warning}>
          Salvar este grupo encerra as conduções autônomas em curso até um novo aval do usuário.
        </p>
        <GroupActions
          title="a autonomia"
          pending={groupPending.autonomia}
          saving={savingGroup.autonomia}
          notice={notices.autonomia}
          describedBy="aviso-autonomia"
          onDiscard={() => discard('autonomia')}
          onSave={() => void save('autonomia')}
          onReload={reloadFromDisk}
        />
      </section>
    </>
  );
}
