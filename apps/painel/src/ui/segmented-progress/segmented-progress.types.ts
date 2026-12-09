/** Tom de cor de um segmento da barra. */
export type SegmentTone = 'neutral' | 'primary' | 'accent' | 'info' | 'success' | 'warning' | 'danger';

/** Um trecho da barra, proporcional ao `value`. */
export interface ProgressSegment {
  /** Identificador estável do segmento, usado como chave e entregue ao `onSegmentClick`. */
  id: string;
  /** Rótulo do segmento, usado na legenda e no texto equivalente da barra. */
  label: string;
  /** Quantidade do segmento; a largura é a fração dele na soma de todos. */
  value: number;
  /** Cor do segmento, sempre por token do tema. */
  tone: SegmentTone;
}

export interface SegmentedProgressProps {
  /** Nome acessível da barra; o texto equivalente dos valores é montado a partir dele. */
  label: string;
  /** Segmentos da barra, na ordem em que aparecem. */
  segments: readonly ProgressSegment[];
  /** Posição da legenda: `below` (padrão) abaixo da barra, `inline` ao lado, `none` sem legenda. */
  legend?: 'inline' | 'below' | 'none';
  /** Com a função, cada segmento vira um botão e recebe o `id` do segmento escolhido. */
  onSegmentClick?: (id: string) => void;
}
