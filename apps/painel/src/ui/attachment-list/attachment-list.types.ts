import type { ComponentPropsWithoutRef } from 'react';

export type AttachmentKind = 'image' | 'video' | 'text' | 'other';

export interface AttachmentItem {
  /** Identificador estável do anexo. */
  id: string;
  /** Nome do arquivo mostrado e usado nos rótulos dos botões. */
  name: string;
  /** Tipo do anexo; define o ícone quando não há miniatura. */
  kind: AttachmentKind;
  /** Endereço da imagem; só imagem com url mostra miniatura. */
  url?: string;
  /** Tamanho em bytes; aparece legível ao lado do nome. */
  size?: number;
}

export interface AttachmentListProps extends Omit<ComponentPropsWithoutRef<'ul'>, 'children'> {
  /** Nome acessível da lista. */
  label: string;
  /** Anexos exibidos; sem anexos a lista não renderiza. */
  items: readonly AttachmentItem[];
  /** Chamada com o id ao abrir um anexo; sem ela o anexo não é um botão. */
  onOpen?: (id: string) => void;
  /** Chamada com o id ao remover um anexo; sem ela não há botão de remover. */
  onRemove?: (id: string) => void;
}
