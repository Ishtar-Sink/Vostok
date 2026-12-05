---
id: SPEC-001
title: "Contagem de caracteres e saída JSON"
status: planned
author: "Autor Exemplo"
created_at: 2026-11-19T17:37:45Z
updated_at: 2026-11-19T17:39:17Z
tags: []
type: improvement
source: "draft/SPEC-001-contagem-de-caracteres-e-saida-json.md"
refined_at: 2026-11-19T17:37:45Z
adjustments: 0
adjusted_at: null
content_hash: fda7a2a8e97d9bd0172380e22044693bf6b0a95c3da4963790760087076c3493
approved_disk: [bin/contar.sh=existe, tests/rodar.sh=existe, docs/opcoes.md=ausente, docs/uso.md=existe]
approved_at: 2026-11-19T17:38:06Z
approved_hash: fda7a2a8e97d9bd0172380e22044693bf6b0a95c3da4963790760087076c3493
status_history: 2026-11-19T17:38:06Z approved; 2026-11-19T17:39:17Z planned
---

# Contagem de caracteres e saída JSON - Especificação Refinada

O contador de linhas e palavras ganha a contagem de caracteres, um documento das opções e a saída em JSON.

## Objetivo

Permitir contar caracteres, consultar as opções num documento próprio e obter as três contagens em JSON.

## Estado atual

**O que o usuário vê hoje.** `bin/contar.sh --linhas` e `--palavras` imprimem um número; as opções estão em `docs/uso.md`.

**Como funciona por dentro.** `bin/contar.sh` escolhe a opção num `case` e usa `wc`; `tests/rodar.sh` roda as funções `teste_*` sobre `tests/exemplo.txt`.

## Escopo

### Dentro do escopo

- Opção `--caracteres`.
- Documento `docs/opcoes.md` e apontamento em `docs/uso.md`.
- Opção `--json`.

### Fora do escopo

- Outras opções de contagem.
- Leitura de entrada padrão.

## Requisitos funcionais

| ID | Requisito |
|---|---|
| RF-01 | `contar.sh --caracteres <arquivo>` imprime o número de caracteres, com `wc -m`. |
| RF-02 | `docs/opcoes.md` documenta as três opções e `docs/uso.md` passa a apontar para ele. |
| RF-03 | `contar.sh --json <arquivo>` imprime `{"linhas":N,"palavras":N,"caracteres":N}`. |

## Requisitos não funcionais

| ID | Requisito | Como verificar |
|---|---|---|
| RNF-01 | Roda em bash 3.2 e sem rede. | `bash tests/rodar.sh` passa. |

## Regras de negócio

| ID | Regra |
|---|---|
| RN-01 | Opção desconhecida imprime `opção desconhecida: <opção>` em stderr e sai com 2. |

## Fluxos

### Fluxo principal

1. A pessoa roda `bin/contar.sh <opção> <arquivo>`.
2. O script imprime a contagem pedida.

### Fluxos alternativos

- Opção desconhecida: mensagem em stderr e código 2 (RN-01).

## Casos de borda

| ID | Situação | Comportamento esperado | Requisitos |
|---|---|---|---|
| CB-01 | Arquivo vazio | Todas as contagens valem 0. | RF-01, RF-03 |

## Contratos e interfaces

`contar.sh --json <arquivo>` imprime uma linha `{"linhas":N,"palavras":N,"caracteres":N}`.

## Componentes afetados

| Caminho | Ação | Motivo |
|---|---|---|
| `bin/contar.sh` | alterar | Novas opções (RF-01, RF-03). |
| `tests/rodar.sh` | alterar | Testes das novas opções (CT-01, CT-03). |
| `docs/opcoes.md` | criar | Documento das opções (RF-02). |
| `docs/uso.md` | alterar | Aponta para o documento (RF-02). |

## Premissas e dependências

- `wc -m` conta caracteres no ambiente de execução.

## Riscos

| Risco | Impacto | Mitigação |
|---|---|---|
| `wc -m` conta bytes em locale C | Contagem diferente em texto acentuado | O exemplo usa só ASCII. |

## Casos de teste

| ID | Cenário | Passos | Resultado esperado | Requisitos |
|---|---|---|---|---|
| CT-01 | Caracteres | `bash tests/rodar.sh caracteres` | `ok teste_caracteres` | RF-01 |
| CT-02 | Documento | Abrir `docs/opcoes.md` e `docs/uso.md` | As três opções documentadas e o apontamento | RF-02 |
| CT-03 | JSON | `bash tests/rodar.sh json` | `ok teste_json` | RF-03 |

## Critérios de aceite

- [ ] `--caracteres` e `--json` imprimem o esperado e a suíte passa (RF-01, RF-03).
- [ ] `docs/opcoes.md` documenta as três opções (RF-02).

## Referências

| Tipo | Referência | Uso |
|---|---|---|
| Código | `bin/contar.sh` | Contador atual. |

## O que mudou

| # | Assunto | Estado no Original | Estado Refinado |
|---|---|---|---|
| 1 | Opções | Linhas e palavras | Mais caracteres e JSON |

## Registro de decisões

| # | Decisão | Alternativa descartada | Motivo | Origem |
|---|---|---|---|---|
| 1 | JSON em uma linha, sem espaços | Saída indentada | Mais simples de comparar nos testes | Rascunho |

## Pendências

| # | Pendência | Opções em aberto |
|---|---|---|
| - | Nenhuma | - |

## Histórico de ajustes

| # | Data | Origem | Resumo |
|---|---|---|---|
