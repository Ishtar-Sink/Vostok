import type { ComponentPropsWithoutRef } from 'react';

export interface FileDropProps
  extends Omit<ComponentPropsWithoutRef<'div'>, 'children' | 'onChange' | 'onDrop' | 'onPaste'> {
  /** Texto do botão que abre a escolha de arquivo. */
  label: string;
  /** Tipos aceitos, no formato do atributo `accept` (`image/*,.txt`). */
  accept?: string;
  /** Aceita mais de um arquivo por vez; sem ele entrega só o primeiro. */
  multiple?: boolean;
  /** Tamanho máximo de cada arquivo, em bytes. */
  maxSize?: number;
  /** Chamada com os arquivos aceitos, escolhidos, soltos ou colados. */
  onFiles: (files: File[]) => void;
  /** Recebe também os arquivos colados na página. */
  paste?: boolean;
  /** Texto de ajuda abaixo da área. */
  help?: string;
  /** Mensagem de erro externa; vale mais que o aviso de arquivo descartado. */
  error?: string;
}
