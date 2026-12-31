---
name: publish-version
description: "Publica uma versão nova do vostok neste repositório, do levantamento à release no GitHub: escolhe o número, escreve a seção do CHANGELOG, sobe a versão da CLI, roda a suíte completa, faz o commit, o push da main e a tag, acompanha o workflow, troca as notas da release e reinstala a CLI. Use quando o usuário pedir para publicar, lançar, gerar ou soltar uma versão nova do vostok, como \"gera uma nova versão\", \"publica a versão\", \"lança a 0.20.0\", \"dá push e gera a versão\", ou para retomar uma release que falhou."
allowed-tools: Read Edit Write Bash(vostok *) Bash(git *) Bash(gh *) Bash(cargo *) Bash(pnpm *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok commit check, vostok commit commit, vostok --version"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Publicar versão

Leva a `main` local a uma release publicada do vostok, com as notas certas e a CLI nova instalada nesta máquina.

## Termos

- **Tag anterior:** a última tag `vX.Y.Z`, impressa por `git describe --tags --abbrev=0`.
- **Seção da versão:** o bloco `## [X.Y.Z] - AAAA-MM-DD` no topo do `CHANGELOG.md`.
- **Arquivos da versão:** `CHANGELOG.md`, `apps/cli/Cargo.toml`, `apps/cli/Cargo.lock` e `apps/cli/tests/base.rs`. São os únicos do commit da versão.
- **Workflow:** `.github/workflows/release.yml`, disparado pela tag. Compila e testa em quatro plataformas e cria a release só se todas passarem.
- **Versão de teste:** versão com sufixo, como `1.0.0-beta.1`. Sai da branch dela, como pré-lançamento, e não vira a última versão. Segue a seção [Versão de teste](#versão-de-teste).

## Regras

[publish-version-01]: O pedido para publicar ou gerar a versão autoriza o commit dos arquivos da versão, o push da `main`, o envio da tag e a troca das notas ([project/release-03]). Não pergunte de novo por essas ações. Pedido só de push, ou só de commit, não autoriza a tag.
[publish-version-02]: Número da versão: o que o usuário disser. Sem número, com itens em "Recursos" ou uma mudança que quebra o uso, suba o segundo número (`0.19.0` para `0.20.0`); só com melhorias e correções, suba o terceiro (`0.19.0` para `0.19.1`). Passar para `1.0.0` é sempre decisão do usuário.
[publish-version-03]: Nada é enviado antes de a suíte completa passar nesta máquina. Falha que passa isolada só é aceita com a causa explicada na resposta.
[publish-version-04]: Tag já enviada não é movida nem apagada, e release publicada não é removida, sem a decisão do usuário.
[publish-version-05]: Mudanças pendentes fora dos arquivos da versão não entram no commit, e o push não as leva. Cite as de `apps/` e `packages/`, que ficariam fora da versão.
[publish-version-06]: Atualizar os projetos e responder issues não fazem parte desta skill: ofereça na resposta.
[publish-version-07]: Versão de teste nunca passa pela `main` e só sai com o número dito pelo usuário. O pedido para publicá-la autoriza o push da branch dela, no lugar do push da `main`. Os outros projetos só a recebem a pedido.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Levantar o que entra
- [ ] 3. Escrever a seção e subir a versão
- [ ] 4. Rodar a suíte completa
- [ ] 5. Commitar e enviar
- [ ] 6. Acompanhar o workflow
- [ ] 7. Trocar as notas
- [ ] 8. Reinstalar a CLI
- [ ] 9. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill publish-version
```

### 2. Levantar o que entra

Execute:

```bash
git fetch --tags origin
git status -sb
git describe --tags --abbrev=0
git log --oneline <tag-anterior>..HEAD
git status --short apps packages
vostok commit check
```

**PARE** e responda com o template `blocker` se a branch não for a `main` (salvo na [versão de teste](#versão-de-teste)), se ela estiver atrás do `origin/main`, se o `vostok commit check` recusar ou se não houver commit desde a tag anterior.

**PARE** e pergunte com o template `question` se houver mudança pendente em `apps/` ou `packages/`: publicar sem ela ou esperar.

Para cada spec citada nos commits, leia "O que foi entregue" em `vostok/work/.archive/<SPEC_ID>/content.md` (ou o `executivo.html` em `docs/specs/<SPEC_ID>/`) e o corpo do commit. Spec implementada e ainda não finalizada não impede a versão: use o corpo do commit e cite-a na resposta.

### 3. Escrever a seção e subir a versão

Escolha o número por [publish-version-02] e escreva a seção no topo do `CHANGELOG.md`, no formato de [project/release-01] e [project/release-02], imitando a versão anterior: um item por mudança que o usuário percebe, com `(SPEC-NNN)` e `issue #N` quando houver. Diga nos itens o que obriga uma ação de quem atualiza, como rodar o `vostok update`. Confira com `--help` cada comando citado.

Troque o número nos outros arquivos da versão, uma ocorrência em cada:

| Arquivo | Trecho |
|---|---|
| `apps/cli/Cargo.toml` | `version = "X.Y.Z"` do pacote |
| `apps/cli/Cargo.lock` | `version` logo abaixo de `name = "vostok"` |
| `apps/cli/tests/base.rs` | `vostok X.Y.Z\n` |

### 4. Rodar a suíte completa

Execute em segundo plano, nesta ordem, e veja o código de saída de cada comando direto, nunca depois de um pipe:

```bash
cargo test --locked --no-fail-fast --manifest-path apps/cli/Cargo.toml
mkdir -p "<pasta-temporária-longa>" && TMPDIR="<pasta-temporária-longa>" cargo test --locked --manifest-path apps/cli/Cargo.toml --test context_package
cargo clippy --locked --manifest-path apps/cli/Cargo.toml --all-targets --features painel -- -D warnings
cargo fmt --manifest-path apps/cli/Cargo.toml --check
cargo build --locked --manifest-path apps/cli/Cargo.toml --features painel
pnpm --dir apps/painel exec vitest run
```

O `cargo build` com `painel` vem antes do Vitest porque o `cargo test` deixa um binário sem o painel, e `settings-search-real.test.mjs` falha com ele.

A segunda linha repete os testes de tamanho do contexto numa pasta com caminho de uns 150 caracteres, como a do macOS: a saída inclui o caminho do projeto, e um contexto perto do limite passa no Linux e falha só no workflow (ocorreu na primeira tag da 0.19.0).

Com falha, repita só o teste que falhou, cinco vezes:

- Passa sempre e mede tempo (já ocorreu com `core_status_with_one_hundred_children_is_fast`, limite de 200 ms): foi a carga da máquina. Siga e cite.
- Continua falhando: **PARE** e responda com o template `blocker`. A correção segue o ciclo do harness, não esta skill.

### 5. Commitar e enviar

Execute, um por vez, e pare no primeiro erro:

```bash
vostok commit commit CHANGELOG.md apps/cli/Cargo.toml apps/cli/Cargo.lock apps/cli/tests/base.rs <<'MSG'
chore(release): bump vostok to X.Y.Z
MSG
vostok commit check
git push origin main
git tag -a vX.Y.Z -m "vostok X.Y.Z"
git push origin vX.Y.Z
```

### 6. Acompanhar o workflow

Pegue o ID com `gh run list --workflow release.yml -L 1 --json databaseId,status,headBranch`, confira que `headBranch` é a tag e espere em segundo plano até `status` ser `completed`:

```bash
gh run view <ID> --json status,conclusion,jobs
```

Com falha, leia `gh run view <ID> --log-failed` e siga pela causa:

| Causa | O que fazer |
|---|---|
| Teste de tempo ou queda da rede | `gh run rerun <ID> --failed`, uma vez |
| Teste que só falha numa plataforma, limite de tamanho do binário ou outro defeito real | **PARE** e pergunte com o template `question`: corrigir e refazer a mesma versão, o que apaga e recria a tag ainda sem release, ou corrigir e subir o terceiro número |
| Segunda falha no mesmo ponto | **PARE** e responda com o template `blocker` |

### 7. Trocar as notas

Escreva a seção da versão, sem o título, num arquivo temporário fora do projeto e execute:

```bash
awk -v v="X.Y.Z" 'index($0, "## [" v "]") == 1 { on = 1; next } /^## \[/ { on = 0 } on' CHANGELOG.md > <arquivo>
gh release edit vX.Y.Z --notes-file <arquivo>
gh release view vX.Y.Z --json isDraft,body,assets
```

Confira que o corpo é o da seção, que `isDraft` é `false` e que há oito arquivos: quatro `.tar.gz` e quatro `.sha256`.

### 8. Reinstalar a CLI

Execute em segundo plano ([project/release-local-01]):

```bash
cargo install --path apps/cli --features painel
install -m 755 ~/.cargo/bin/vostok ~/.local/bin/vostok
vostok --version
```

A versão impressa tem que ser a publicada. Falha aqui não desfaz a release: siga [project/release-local-02].

### 9. Responder ao usuário

Execute `vostok commit check` e responda com o template `completion`:

- **O que foi feito:** a versão, o link da release, os itens principais das notas e o commit.
- **Verificação:** o resultado da suíte, do workflow por plataforma e a versão instalada.
- **Pendências:** falhas aceitas com a causa, mudanças que ficaram fora e o aviso de reiniciar os painéis abertos.
- **Próximos passos:** atualizar os projetos (skill `update-vostok-projects`) e, com issue corrigida na versão, responder a issue (skill `triage-harness-issue`).

## Versão de teste

Siga os mesmos passos, com estas diferenças:

| Passo | O que muda |
|---|---|
| 2 | A branch é a da versão de teste, como `beta/1.0.0`, e não a `main`. Ela não pode estar atrás da própria branch no `origin`, quando já foi enviada. |
| 3 | O número leva o sufixo nos quatro arquivos, como `1.0.0-beta.1`. A seguinte é a `1.0.0-beta.2`. |
| 5 | No lugar do `git push origin main`, `git push -u origin <branch>`. A tag leva o sufixo: `v1.0.0-beta.1`. |
| 7 | Confira também que a release está marcada como pré-lançamento e que a última versão continua sendo a oficial, com os comandos abaixo. |
| 9 | Diga como instalar a versão de teste, com `sh install.sh --version 1.0.0-beta.1`, e como voltar à oficial, com `sh install.sh`. |

```bash
gh release view v1.0.0-beta.1 --json isPrerelease
gh api repos/{owner}/{repo}/releases/latest --jq .tag_name
```

O primeiro imprime `{"isPrerelease":true}`, e o segundo, a tag da última versão oficial. Se a versão de teste aparecer no segundo, corrija na hora com `gh release edit v1.0.0-beta.1 --prerelease --latest=false` e avise o usuário.

**Oficial depois das versões de teste:** a tag anterior dela é a última sem sufixo, e não a última versão de teste. No passo 2, obtenha-a com o comando abaixo e use-a em todo o levantamento. A seção da oficial no `CHANGELOG.md` reúne também o que saiu nas versões de teste.

```bash
git describe --tags --abbrev=0 --exclude '*-*'
```
