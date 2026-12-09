# Modo escuro: diagnóstico e paleta proposta

Data: 2026-12-09. Estudo de leitura, sem mudança no código (RN-12).

## Resumo

O usuário relata: "o dark mode do vega é bastante ruim de ser usado pelas cores usadas e falta de profundidade. acaba tudo ficando meio chapado e sem destaque no que precisa".
O diagnóstico confirma o relato: os níveis de superfície do escuro atual distam entre si de 1,08 a 1,11, e os rótulos de seção ficam abaixo de 4,5:1.
A proposta traz quatro níveis de superfície por elevação, cada um mais claro que o anterior, e cores de destaque com o contraste calculado.
A escolha da paleta fica com o usuário (seção "Escolha do usuário").

## Diagnóstico do escuro atual

### Cores

Tokens do bloco `[data-theme='dark']` de `apps/painel/src/theme/tokens.css`, igual ao da Vega.

| Token | Valor | Uso |
|---|---|---|
| `--bg` | `#0b0816` | fundo da página |
| `--bg-elevated` | `#110b21` | fundo elevado da página |
| `--surface` | `#181028` | cartões, tabelas, menu lateral |
| `--surface-muted` | `#130d22` | superfície rebaixada |
| `--surface-hover` | `#241a3d` | passar o mouse |
| `--border` | `#2f2250` | borda comum |
| `--border-strong` | `#45337a` | borda de ênfase |
| `--elevation-1` | `#181028` | nível 1 (igual a `--surface`) |
| `--elevation-2` | `#201638` | menus e popovers |
| `--elevation-3` | `#2a1d4a` | diálogos e gavetas |
| `--primary` | `#a78bfa` | ação principal, links |
| `--primary-hover` | `#c4b5fd` | primário ao passar o mouse |
| `--primary-bright` | `#c084fc` | primário vivo |
| `--primary-soft` | `#2b1d52` | fundo suave do primário |
| `--primary-on` | `#12082b` | texto sobre o primário |
| `--accent` | `#22d3ee` | acento |
| `--accent-fill` | `#06b6d4` | preenchimento do acento |
| `--accent-bright` | `#67e8f9` | acento vivo |
| `--accent-soft` | `#0f3342` | fundo suave do acento |
| `--text` | `#f5f1ff` | texto principal |
| `--text-muted` | `#b1a5cf` | texto secundário |
| `--text-faint` | `#7a6c9e` | rótulos e texto apagado |
| `--success` | `#34d399` | sucesso |
| `--success-soft` | `#0e2e27` | fundo suave do sucesso |
| `--warning` | `#fbbf24` | alerta |
| `--warning-soft` | `#33260b` | fundo suave do alerta |
| `--danger` | `#fb7185` | perigo |
| `--danger-soft` | `#3a1222` | fundo suave do perigo |
| `--info` | `#38bdf8` | informação |
| `--info-soft` | `#0c2c42` | fundo suave da informação |

Sombras (`--shadow-sm`, `--shadow-md`, `--shadow-lg`): preto de 45% a 65% de opacidade, com um anel roxo de 8% a 14% nas duas maiores. Sobre um fundo quase preto, a sombra preta quase não aparece.

### Níveis de superfície

| Degrau | Valor | Razão |
|---|---|---|
| `--bg` para `--surface` | `#0b0816` para `#181028` | 1,08 |
| `--surface` para `--elevation-2` | `#181028` para `#201638` | 1,08 |
| `--elevation-2` para `--elevation-3` | `#201638` para `#2a1d4a` | 1,11 |
| `--border` sobre `--surface` | `#2f2250` sobre `#181028` | 1,28 |

Os quatro níveis ficam todos entre 1,08 e 1,11 do vizinho: o olho lê tudo como a mesma camada. A conta de cada par está no grupo `atual` da tabela de contraste.

### Onde o destaque se perde

1. **Cartões e tabelas quase iguais ao fundo** (`--surface` sobre `--bg`, 1,08): o cartão de pendências e as tabelas de requisitos e de specs só se distinguem pela borda fina, nas duas telas.
2. **Etiqueta `rascunho` quase invisível** (tela de specs e ordem das specs do projeto): o fundo da etiqueta fica quase da cor do cartão e o texto em `--text-muted` some junto.
3. **Rótulos de seção em `--text-faint`** (`ANDAMENTO`, `ORDEM DAS SPECS`, `PENDÊNCIAS`, `AVAL`, `EM ANDAMENTO` no menu): `#7a6c9e` sobre `#181028` fica abaixo de 4,5:1 (ver `atual` na tabela de contraste).
4. **Item ativo do menu lateral** (`Projetos` e `Specs`): só um tom mais claro que o fundo (`--primary-soft`), pouco destacado do menu inteiro.
5. **Bordas quase invisíveis** (`--border` sobre `--surface`, 1,28): as linhas das tabelas e os separadores mal aparecem, então a estrutura da página se perde.

![Projeto no escuro atual](modo-escuro/imagens/atual-projeto.png)

![Specs no escuro atual](modo-escuro/imagens/atual-specs.png)

## Paleta proposta

### Níveis por elevação

| Nível | Token | Valor | Onde |
|---|---|---|---|
| N0 | `--bg` | `#09070f` | fundo da página |
| N1 | `--surface` e `--elevation-1` | `#181230` | cartões, tabelas, menu lateral |
| N2 | `--elevation-2` e `--surface-hover` | `#261e4a` | menus, popovers e passar o mouse |
| N3 | `--elevation-3` | `#352a62` | diálogos e gavetas |

Regra de profundidade: cada nível é mais claro que o anterior, e a sombra sozinha não separa níveis no escuro.

### Cores de destaque

| Papel | Token | Valor |
|---|---|---|
| Texto principal | `--text` | `#f6f3ff` |
| Texto secundário | `--text-muted` | `#c3b9de` |
| Texto apagado | `--text-faint` | `#a399c4` |
| Primária | `--primary` | `#b79cff` |
| Texto sobre a primária | `--primary-on` | `#0c0a14` |
| Acento | `--accent` | `#56d6ef` |
| Sucesso | `--success` | `#4ade9d` |
| Alerta | `--warning` | `#fbbf24` |
| Perigo | `--danger` | `#ff7b93` |
| Informação | `--info` | `#4cc2ff` |
| Borda | `--border` | `#4a3f7d` |
| Borda de ênfase | `--border-strong` | `#6b5fa3` |
| Fundo suave primário | `--primary-soft` | `#2d2060` |
| Fundo suave acento | `--accent-soft` | `#0f3a4a` |
| Fundo suave sucesso | `--success-soft` | `#0f3a2c` |
| Fundo suave alerta | `--warning-soft` | `#3d2c0a` |
| Fundo suave perigo | `--danger-soft` | `#4a1526` |
| Fundo suave informação | `--info-soft` | `#0e3450` |

### Contraste de cada par

A `--border` é só decorativa: nenhum texto fica sobre ela. Texto vai em 4,5:1 e a borda de ênfase em 3:1.

<!-- contraste:inicio -->
| Grupo | Par | Texto | Fundo | Mínimo |
|---|---|---|---|---|
| atual | text | `#f5f1ff` | `#181028` | informativo |
| atual | text-muted | `#b1a5cf` | `#181028` | informativo |
| atual | text-faint | `#7a6c9e` | `#181028` | informativo |
| atual | primary | `#a78bfa` | `#181028` | informativo |
| atual | degrau bg para surface | `#181028` | `#0b0816` | informativo |
| atual | degrau surface para elevation-2 | `#201638` | `#181028` | informativo |
| atual | degrau elevation-2 para elevation-3 | `#2a1d4a` | `#201638` | informativo |
| atual | border | `#2f2250` | `#181028` | informativo |
| proposta | text em N0 | `#f6f3ff` | `#09070f` | 4.5 |
| proposta | text em N1 | `#f6f3ff` | `#181230` | 4.5 |
| proposta | text em N2 | `#f6f3ff` | `#261e4a` | 4.5 |
| proposta | text em N3 | `#f6f3ff` | `#352a62` | 4.5 |
| proposta | text-muted em N0 | `#c3b9de` | `#09070f` | 4.5 |
| proposta | text-muted em N1 | `#c3b9de` | `#181230` | 4.5 |
| proposta | text-muted em N2 | `#c3b9de` | `#261e4a` | 4.5 |
| proposta | text-muted em N3 | `#c3b9de` | `#352a62` | 4.5 |
| proposta | text-faint em N0 | `#a399c4` | `#09070f` | 4.5 |
| proposta | text-faint em N1 | `#a399c4` | `#181230` | 4.5 |
| proposta | text-faint em N2 | `#a399c4` | `#261e4a` | 4.5 |
| proposta | text-faint em N3 | `#a399c4` | `#352a62` | 4.5 |
| proposta | primary em N0 | `#b79cff` | `#09070f` | 4.5 |
| proposta | primary em N1 | `#b79cff` | `#181230` | 4.5 |
| proposta | primary em N2 | `#b79cff` | `#261e4a` | 4.5 |
| proposta | primary em N3 | `#b79cff` | `#352a62` | 4.5 |
| proposta | accent em N1 | `#56d6ef` | `#181230` | 4.5 |
| proposta | accent em N3 | `#56d6ef` | `#352a62` | 4.5 |
| proposta | success em N1 | `#4ade9d` | `#181230` | 4.5 |
| proposta | success em N3 | `#4ade9d` | `#352a62` | 4.5 |
| proposta | warning em N1 | `#fbbf24` | `#181230` | 4.5 |
| proposta | warning em N3 | `#fbbf24` | `#352a62` | 4.5 |
| proposta | danger em N1 | `#ff7b93` | `#181230` | 4.5 |
| proposta | danger em N3 | `#ff7b93` | `#352a62` | 4.5 |
| proposta | info em N1 | `#4cc2ff` | `#181230` | 4.5 |
| proposta | info em N3 | `#4cc2ff` | `#352a62` | 4.5 |
| proposta | primary-on em primary | `#0c0a14` | `#b79cff` | 4.5 |
| proposta | primary-soft | `#cdb9ff` | `#2d2060` | 4.5 |
| proposta | accent-soft | `#7fe4f5` | `#0f3a4a` | 4.5 |
| proposta | success-soft | `#6ee7b0` | `#0f3a2c` | 4.5 |
| proposta | warning-soft | `#fcd34d` | `#3d2c0a` | 4.5 |
| proposta | danger-soft | `#ff9aad` | `#4a1526` | 4.5 |
| proposta | info-soft | `#7dd3fc` | `#0e3450` | 4.5 |
| proposta | border-strong em N0 | `#6b5fa3` | `#09070f` | 3.0 |
| proposta | border-strong em N1 | `#6b5fa3` | `#181230` | 3.0 |
| proposta | degrau N0 para N1 | `#181230` | `#09070f` | 1.1 |
| proposta | degrau N1 para N2 | `#261e4a` | `#181230` | 1.1 |
| proposta | degrau N2 para N3 | `#352a62` | `#261e4a` | 1.1 |
| proposta | border (decorativo) | `#4a3f7d` | `#181230` | decorativo |
<!-- contraste:fim -->

## Como recalcular

```bash
node docs/estudos/modo-escuro/contraste.mjs docs/estudos/modo-escuro.md
```

## Escolha do usuário

Escolhida em 2026-12-09, na parada da onda 1 da SPEC-117: a proposta do estudo, sem ajustes ("Proposta do estudo"). Os tokens escuros da TASK-04 seguem os quatro níveis e as cores de destaque da seção "Paleta proposta", que prevalecem sobre a A2 no tema escuro (RN-11).
