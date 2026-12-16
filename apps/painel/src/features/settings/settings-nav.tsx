import { Button } from '../../ui/button/button';
import type { SettingsGroupView } from './settings-fields';
import type { CategoryMark } from './settings-marks';
import styles from './settings-nav.module.css';

function markOf(mark: CategoryMark | undefined): { tone: 'danger' | 'primary'; label: string } | null {
  if (mark?.error) return { tone: 'danger', label: 'Com erro' };
  if (mark?.changed) return { tone: 'primary', label: 'Com mudanças não salvas' };
  return null;
}

/** A lista das categorias, à direita do painel: nome, resumo e o ponto de mudança ou de erro. */
export function SettingsNav({ groups, current, marks, onSelect }: {
  groups: SettingsGroupView[];
  current: string;
  marks: Record<string, CategoryMark>;
  onSelect: (nome: string) => void;
}) {
  return (
    <nav aria-label="Categorias" className={styles.nav}>
      <ul className={styles.list}>
        {groups.map((group) => {
          const mark = markOf(marks[group.name]);
          return (
            <li key={group.name}>
              <Button variant="ghost" block aria-current={group.name === current ? 'page' : undefined} className={styles.item} onClick={() => onSelect(group.name)}>
                <span className={styles.name}>{group.name}</span>
                <span className={styles.summary}>{group.summary}</span>
                {mark ? <span role="img" aria-label={mark.label} className={styles.dot} data-tone={mark.tone} /> : null}
              </Button>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
