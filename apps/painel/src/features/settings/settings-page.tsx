import { useEffect, useMemo, useRef, useState } from 'react';
import { ALL_SETTINGS_URL, saveAllSettings, useResource, type AllSettings, type CatalogValue } from '../../shared/api';
import { ConfirmPopover } from '../../ui/confirm-popover/confirm-popover';
import { ErrorState } from '../../ui/error-state/error-state';
import { COMPACT_QUERY } from '../../ui/app-shell/app-shell.constants';
import { useMediaQuery } from '../../ui/app-shell/use-media-query';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { changedValues, filesFor, localErrors, structuralChanges, type Draft } from './settings-draft';
import { anchorOf, groupsOf } from './settings-fields';
import { barState, type BarNotice } from './settings-bar-state';
import { SettingsLayout } from './settings-layout';
import { SettingsSaveBar } from './settings-savebar';
import saveBarStyles from './settings-savebar.module.css';
import { SettingsSearchField } from './settings-search-field';
import { searchSettings } from './settings-search';
import styles from './settings-page.module.css';
import { useLeaveGuard } from './use-leave-guard';

const HIGHLIGHT_MS = 3000;
const SAVED_MS = 6000;

function groupOfKey(data: AllSettings, chave: string): string | null {
  return data.chaves.find((key) => key.chave === chave)?.categoria ?? null;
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
  const [notice, setNotice] = useState<BarNotice | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [group, setGroup] = useState<string | null>(null);
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState('');
  const compact = useMediaQuery(COMPACT_QUERY);
  const leaveRef = useRef<HTMLDivElement>(null);
  const scrollTarget = useRef<string | null>(null);
  const focusTarget = useRef(false);

  const data = saved ?? (resource.kind === 'ready' ? resource.data : null);
  const changes = data ? changedValues(data, draft) : {};
  const changeCount = Object.keys(changes).length;
  const guard = useLeaveGuard(changeCount > 0);
  const search = useMemo(() => (data ? searchSettings(data, query) : null), [data, query]);
  const searching = search !== null && search.terms.length > 0;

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
    if (focusTarget.current) {
      target.querySelector<HTMLElement>('input, select, textarea, [role="switch"], button')?.focus({ preventScroll: true });
      focusTarget.current = false;
    }
  });

  useEffect(() => {
    if (notice?.kind !== 'saved') return;
    const timer = setTimeout(() => setNotice(null), SAVED_MS);
    return () => clearTimeout(timer);
  }, [notice]);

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
    if (notice?.kind === 'saved') setNotice(null);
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


  async function send() {
    setConfirming(false);
    setSaving(true);
    const files = Object.keys(filesFor(data!, Object.keys(changes)));
    const result = await saveAllSettings(filesFor(data!, Object.keys(changes)), changes);
    setSaving(false);
    if (result.ok) {
      setSaved(result.data);
      setDraft({});
      setErrors({});
      setNotice({ kind: 'saved', files });
    } else if (result.status === 409 && 'arquivo' in result) {
      setNotice({ kind: 'refused', text: `O arquivo ${result.arquivo} mudou fora do painel.`, conflict: true, fields: false });
    } else if (result.status === 422 && 'erros' in result) {
      const known = Object.fromEntries(Object.entries(result.erros).filter(([chave]) => groupOfKey(data!, chave)));
      const loose = Object.entries(result.erros).filter(([chave]) => !groupOfKey(data!, chave)).map(([, text]) => text);
      setErrors(known);
      setNotice({ kind: 'refused', text: loose.join(' '), conflict: false, fields: true });
    } else if ('message' in result) {
      setNotice({ kind: 'refused', text: result.message, conflict: false, fields: false });
    }
  }

  function save() {
    const local = localErrors(data!, draft);
    if (Object.keys(local).length > 0) {
      setNotice(null);
      setErrors(local);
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

  function openAdvanced(categoria: string) {
    setAdvancedOpen((open) => new Set(open).add(categoria));
  }

  function openResult(categoria: string, chave: string | null) {
    setQuery('');
    setGroup(categoria);
    if (!chave) {
      window.scrollTo(0, 0);
      return;
    }
    openAdvanced(categoria);
    setHighlighted(chave);
    scrollTarget.current = chave;
  }

  function jumpToError() {
    const key = data!.chaves.find((item) => item.chave in errors);
    if (!key) return;
    const inResults = searching && search.groups.some((item) => item.keys.some((found) => found.chave === key.chave));
    if (!inResults) {
      const anchor = anchorOf(data!, `#${key.chave}`);
      setQuery('');
      if (anchor) {
        setGroup(anchor.categoria);
        if (anchor.advanced) openAdvanced(anchor.categoria);
      }
    }
    setHighlighted(key.chave);
    scrollTarget.current = key.chave;
    focusTarget.current = true;
  }

  function reloadFromDisk() {
    setSaved(null);
    setNotice(null);
    setReload(reload + 1);
  }

  return (
    <div className={styles.screen}>
      <PageHeader
        title="Configurações"
        subtitle="Os valores ficam em vostok/config. O que muda pouco fica em Avançado, no pé de cada categoria."
      />
      <SettingsSearchField value={query} onChange={setQuery} compact={compact} />
      <SettingsLayout
        data={data}
        values={draft}
        errors={errors}
        changed={new Set(Object.keys(changes))}
        group={current}
        highlighted={highlighted}
        advancedOpen={advancedOpen}
        panelAddress={`127.0.0.1:${window.location.port}`}
        search={searching ? search : null}
        query={query}
        onGroupChange={openCategory}
        onToggleAdvanced={toggleAdvanced}
        onChange={change}
        onUndo={undo}
        onOpenResult={openResult}
        onClearSearch={() => setQuery('')}
      />
      <SettingsSaveBar state={barState({ data, draft, errors, saving, notice })} onDiscard={discard} onSave={save} onJump={jumpToError} onReload={reloadFromDisk}>
        <ConfirmPopover
          open={confirming}
          className={saveBarStyles.leave}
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
            className={saveBarStyles.leave}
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
      </SettingsSaveBar>
    </div>
  );
}
