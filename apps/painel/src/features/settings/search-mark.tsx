import { markRanges } from './settings-search';
import styles from './search-mark.module.css';

export function Marked({ text, terms }: { text: string; terms: string[] }) {
  return (
    <>
      {markRanges(text, terms).map((part, index) =>
        part.marked ? <mark key={index} className={styles.mark}>{part.text}</mark> : part.text,
      )}
    </>
  );
}
