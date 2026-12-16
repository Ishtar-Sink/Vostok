import { useEffect, useRef, useState } from 'react';
import { ALL_SETTINGS_URL, saveAllSettings, useResource, type AllSettings, type CatalogValue } from '../../shared/api';
import { Button } from '../../ui/button/button';
import { Callout } from '../../ui/callout/callout';
import { ConfirmPopover } from '../../ui/confirm-popover/confirm-popover';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { changedValues, filesFor, localErrors, structuralChanges, type Draft } from './settings-draft';
import { anchorOf, groupsOf } from './settings-fields';
import { changeSummary } from './settings-summary';
import { SettingsLayout } from './settings-layout';
import styles from './settings-page.module.css';
import { useLeaveGuard } from './use-leave-guard';

interface Notice {
  tone: 'success' | 'danger';
  text: string;
  conflict?: boolean;
}

const HIGHLIGHT_MS = 3000;

function PendingText({ data, draft }: { data: AllSettings; draft: Draft }) {
  const { count, categories, structural } = changeSummary(data, draft);
  if (count === 0) return <p className={styles.pending}>Nenhuma mudança.</p>;
  return (
    <p className={styles.pending}>
      <strong>{count === 1 ? '1 mudança' : `${count} mudanças`}</strong> em {categories.join(', ')}
      {structural > 0 ? <span className={styles.structural}> · {structural} estrutural</span> : null}
    </p>
  );
}

function groupOfKey(data: AllSettings, chave: string): string | null {
  return data.chaves.find((key) => key.chave === chave)?.categoria ?? null;
}

function firstGroupWithError(data: AllSettings, errors: Record<string, string>): string | null {
  const key = data.chaves.find((item) => item.chave in errors);
  return key ? key.categoria : null;
}

function structuralDescription(data: AllSettings, draft: Draft): string {
  return structuralChanges(data, draft)
    .map((key) => `${key.rotulo}: ${key.aviso ?? 'mudança estrutural.'}`)
    .join(' ');
}

export function SettingsPage() {
  const [reload, setReload] = useState(0);
  const resource = useResource<AllSettings>(ALL_SETTINGS_URL, reload);
  const [saved, setSaved] = useState<AllSettings | null>(null);
  const [draft, setDraft] = useState<Draft>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState<Notice | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [group, setGroup] = useState<string | null>(null);
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState<Set<string>>(new Set());
  const leaveRef = useRef<HTMLDivElement>(null);
  const scrollTarget = useRef<string | null>(null);

  const data = saved ?? (resource.kind === 'ready' ? resource.data : null);
  const changes = data ? changedValues(data, draft) : {};
  const changeCount = Object.keys(changes).length;
  const guard = useLeaveGuard(changeCount > 0);

  useEffect(() => {
    if (guard.target !== null) leaveRef.current?.querySelector('button')?.focus();
  }, [guard.target]);

  useEffect(() => {
    if (!data) return;
    const follow = () => {
      const anchor = anchorOf(data, window.location.hash);
      if (!anchor) return;
      setGroup(anchor.categoria);
      if (anchor.advanced) setAdvancedOpen((open) => new Set(open).add(anchor.categoria));
      setHighlighted(anchor.chave);
      scrollTarget.current = anchor.chave;
      if (!anchor.chave) window.scrollTo(0, 0);
    };
    follow();
    window.addEventListener('hashchange', follow);
    return () => window.removeEventListener('hashchange', follow);
    // A âncora vale na primeira leitura: os dados devolvidos pela gravação não mudam o destino.
  }, [data === null]);

  useEffect(() => {
    if (!scrollTarget.current) return;
    const target = document.getElementById(scrollTarget.current);
    if (!target) return;
    target.scrollIntoView({ block: 'center' });
    scrollTarget.current = null;
  });

  useEffect(() => {
    if (!highlighted) return;
    const timer = window.setTimeout(() => setHighlighted(null), HIGHLIGHT_MS);
    return () => window.clearTimeout(timer);
  }, [highlighted]);

  if (!data) {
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

  const current = group ?? groupsOf(data)[0]?.name ?? '';

  function change(chave: string, valor: CatalogValue) {
    setDraft((previous) => ({ ...previous, [chave]: valor }));
    setErrors((previous) => {
      const { [chave]: _removed, ...rest } = previous;
      return rest;
    });
    if (notice?.tone === 'success') setNotice(null);
  }

  function toggleAdvanced(categoria: string) {
    setAdvancedOpen((open) => {
      const next = new Set(open);
      if (!next.delete(categoria)) next.add(categoria);
      return next;
    });
  }

  function undo(chave: string) {
    setDraft((previous) => {
      const { [chave]: _removed, ...rest } = previous;
      return rest;
    });
    setErrors((previous) => {
      const { [chave]: _removed, ...rest } = previous;
      return rest;
    });
  }

  function discard() {
    setDraft({});
    setErrors({});
    setNotice(null);
  }

  function showErrors(found: Record<string, string>) {
    setErrors(found);
    const target = firstGroupWithError(data!, found);
    if (target) setGroup(target);
  }

  async function send() {
    setConfirming(false);
    setSaving(true);
    const result = await saveAllSettings(filesFor(data!, Object.keys(changes)), changes);
    setSaving(false);
    if (result.ok) {
      setSaved(result.data);
      setDraft({});
      setErrors({});
      setNotice({ tone: 'success', text: 'Configurações salvas.' });
    } else if (result.status === 409 && 'arquivo' in result) {
      setNotice({ tone: 'danger', text: `O arquivo ${result.arquivo} mudou fora do painel.`, conflict: true });
    } else if (result.status === 422 && 'erros' in result) {
      const known = Object.fromEntries(Object.entries(result.erros).filter(([chave]) => groupOfKey(data!, chave)));
      const loose = Object.entries(result.erros).filter(([chave]) => !groupOfKey(data!, chave)).map(([, text]) => text);
      showErrors(known);
      setNotice(loose.length > 0 ? { tone: 'danger', text: loose.join(' ') } : null);
    } else if ('message' in result) {
      setNotice({ tone: 'danger', text: result.message });
    }
  }

  function save() {
    const local = localErrors(data!, draft);
    if (Object.keys(local).length > 0) {
      showErrors(local);
      return;
    }
    if (structuralChanges(data!, draft).length > 0) {
      setConfirming(true);
      return;
    }
    void send();
  }

  function openCategory(categoria: string) {
    setGroup(categoria);
    window.scrollTo(0, 0);
  }

  function reloadFromDisk() {
    setSaved(null);
    setNotice(null);
    setReload(reload + 1);
  }

  return (
    <>
      <PageHeader
        title="Configurações"
        subtitle="Os valores ficam em vostok/config. O que muda pouco fica em Avançado, no pé de cada categoria."
      />
      <SettingsLayout
        data={data}
        values={draft}
        errors={errors}
        changed={new Set(Object.keys(changes))}
        group={current}
        highlighted={highlighted}
        advancedOpen={advancedOpen}
        panelAddress={`127.0.0.1:${window.location.port}`}
        onGroupChange={openCategory}
        onToggleAdvanced={toggleAdvanced}
        onChange={change}
        onUndo={undo}
      />
      <div className={styles.actions}>
        <PendingText data={data} draft={draft} />
        {notice?.tone === 'success' ? <Callout tone="success" live="polite">{notice.text}</Callout> : null}
        {notice?.tone === 'danger' ? <Callout tone="danger" role="alert" action={notice.conflict ? <Button onClick={reloadFromDisk}>Recarregar</Button> : undefined}>{notice.text}</Callout> : null}
        <Button variant="ghost" disabled={changeCount === 0 || saving} onClick={discard}>
          Descartar
        </Button>
        <Button variant="primary" disabled={changeCount === 0} loading={saving} onClick={save}>
          Salvar
        </Button>
        <ConfirmPopover
          open={confirming}
          className={styles.leave}
          title="Confirmar mudança estrutural"
          description={structuralDescription(data, draft)}
          fieldLabel="Observação"
          confirmLabel="Salvar mesmo assim"
          cancelLabel="Continuar editando"
          tone="danger"
          onConfirm={() => void send()}
          onCancel={() => setConfirming(false)}
        />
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
      </div>
    </>
  );
}
