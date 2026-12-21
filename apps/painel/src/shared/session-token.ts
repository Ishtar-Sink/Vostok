/** Token da sessão que o servidor põe na página; vazio fora do painel servido pela CLI. */
export function sessionToken(): string {
  return document.querySelector('meta[name="vostok-token"]')?.getAttribute('content') ?? '';
}
