import { useEffect, useRef } from 'react';
import { Badge } from '../../ui/badge/badge';
import { Button } from '../../ui/button/button';
import type { SettingsGroupView } from './settings-fields';
import type { CategoryMark } from './settings-marks';
import styles from './settings-nav.module.css';

function markOf(mark: CategoryMark | undefined): { tone: 'danger' | 'primary'; label: string } | null {
  if (mark?.error) return { tone: 'danger', label: 'Com erro' };
  if (mark?.changed) return { tone: 'primary', label: 'Com mudanças não salvas' };
  return null;
}

/** A lista das categorias: nome, resumo e o ponto de mudança ou de erro; na busca, a contagem; em tela compacta, pílulas. */
export function SettingsNav({ groups, current, marks, counts, variant = 'list', onSelect }: {
  groups: SettingsGroupView[];
  current: string;
  marks: Record<string, CategoryMark>;
  counts?: Record<string, number>;
  variant?: 'list' | 'pills';
  onSelect: (nome: string) => void;
}) {
  const navRef = useRef<HTMLElement>(null);
  const pills = variant === 'pills';

  useEffect(() => {
    const nav = navRef.current;
    const item = nav?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!nav || !item || !pills) return;
    nav.scrollLeft = item.offsetLeft - (nav.clientWidth - item.offsetWidth) / 2;
  }, [current, variant]);

  return (
    <nav ref={navRef} aria-label="Categorias" className={styles.nav} data-variant={variant}>
      <ul className={styles.list}>
        {groups.map((group) => {
          const mark = markOf(marks[group.name]);
          const hits = counts?.[group.name];
          return (
            <li key={group.name}>
              <Button
                variant="ghost"
                block
                aria-current={counts === undefined && group.name === current ? 'page' : undefined}
                data-counted={counts ? 'true' : undefined}
                data-empty={hits === 0 ? 'true' : undefined}
                className={styles.item}
                onClick={() => {
                  if (hits !== 0) onSelect(group.name);
                }}
              >
                <span className={styles.name}>{group.name}</span>
                {pills ? null : <span className={styles.summary}>{group.summary}</span>}
                {mark ? <span role="img" aria-label={mark.label} className={styles.dot} data-tone={mark.tone} /> : null}
                {hits === undefined ? null : <Badge tone="neutral" className={styles.hits}>{hits}</Badge>}
              </Button>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
