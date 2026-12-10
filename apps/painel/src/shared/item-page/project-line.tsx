import { onLinkClick } from '../router';
import styles from './item-page.module.css';

export function ProjectLine({ project, wave }: { project?: string; wave?: string }) {
  if (!project) return null;
  return (
    <p className={styles.projectLine}>
      Projeto <a href={`/projetos/${project}`} onClick={onLinkClick}>{project}</a>
      {wave ? ` · Onda ${wave}` : null}
    </p>
  );
}
