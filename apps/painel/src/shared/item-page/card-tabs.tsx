import { Tabs, type TabsProps } from '../../ui/tabs/tabs';
import styles from './item-page.module.css';

export type CardTabsProps = Omit<TabsProps, 'variant'>;

/** Partes dentro de um cartão: as pílulas da `ui/tabs`, com a altura de 32 px da regra `.subtabs`. */
export function CardTabs({ className, ...rest }: CardTabsProps) {
  return <Tabs {...rest} variant="pill" className={[styles.subtabs, className].filter(Boolean).join(' ')} />;
}
