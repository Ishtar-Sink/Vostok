#!/bin/sh
# Falso do gh e do curl nos testes: responde pelas rotas de $VOSTOK_FAKE_GITHUB, sem rede e só com comandos internos.
state="$VOSTOK_FAKE_GITHUB"
tool="${0##*/}"
printf '%s %s\n' "$tool" "$*" >> "$state/chamadas.log"
if [ "$tool" = gh ] && [ "$1" = auth ]; then
  code=1
  if [ -f "$state/gh-auth" ]; then read -r code < "$state/gh-auth"; fi
  exit "$code"
fi
method=GET
endpoint=
input=no
previous=
for arg in "$@"; do
  case "$previous" in
    --method|-X) method="$arg"; previous=; continue ;;
    -H) previous=; continue ;;
  esac
  case "$arg" in
    --method|-X|-H) previous="$arg" ;;
    --input) input=yes ;;
    https://api.github.com/*) endpoint="${arg#https://api.github.com/}" ;;
    api|-*) ;;
    *) if [ -z "$endpoint" ]; then endpoint="$arg"; fi ;;
  esac
done
if [ "$input" = yes ]; then
  while IFS= read -r line || [ -n "$line" ]; do printf '%s\n' "$line"; done >> "$state/entrada.log"
fi
response=
if [ -f "$state/rotas" ]; then
  while read -r route_method route_endpoint route_file || [ -n "$route_method" ]; do
    if [ "$route_method" = "$method" ] && [ "$route_endpoint" = "$endpoint" ]; then
      response="$state/$route_file"
    fi
  done < "$state/rotas"
fi
if [ -z "$response" ]; then
  printf 'HTTP/2.0 404\n\n{"message":"Not Found"}\n'
  if [ "$tool" = gh ]; then exit 1; fi
  exit 0
fi
first=
while IFS= read -r line || [ -n "$line" ]; do
  if [ -z "$first" ]; then first="$line"; fi
  printf '%s\n' "$line"
done < "$response"
case "$first" in
  "HTTP/"*" 2"*) exit 0 ;;
esac
if [ "$tool" = gh ]; then exit 1; fi
exit 0
