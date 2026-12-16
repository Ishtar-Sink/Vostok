import { useLayoutEffect, type RefObject } from 'react';

const PROPERTY = '--page-bar-height';

/** Publica a altura da barra para o botão Voltar ao topo subir por ela. */
export function useBarHeight(ref: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const bar = ref.current;
    if (!bar) return;
    const root = document.documentElement;
    const publish = () => root.style.setProperty(PROPERTY, `${bar.offsetHeight}px`);
    publish();
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(publish);
    observer?.observe(bar);
    return () => {
      observer?.disconnect();
      root.style.removeProperty(PROPERTY);
    };
  }, [ref]);
}
