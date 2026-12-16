// @vitest-environment node
import { execFileSync, spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { searchSettings } from '../src/features/settings/settings-search.ts';

const bin = process.env.VOSTOK_BIN ?? resolve(import.meta.dirname, '../../cli/target/debug/vostok');
const MAX_TRIES = 100;
const TRY_MS = 100;
let dir = '';
let child = null;
let real = null;
let output = '';

function freePort() {
  return new Promise((done, fail) => {
    const server = net.createServer();
    server.once('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });
}

const fold = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

beforeAll(async () => {
  if (!existsSync(bin)) throw new Error('Compile antes: cargo build --manifest-path apps/cli/Cargo.toml --features painel');
  dir = await mkdtemp(join(tmpdir(), 'busca-real-'));
  execFileSync(bin, ['init', '--yes'], { cwd: dir });
  const port = await freePort();
  child = spawn(bin, ['painel', '--sem-navegador', '--porta', String(port), '--pasta', dir]);
  child.stdout.on('data', (chunk) => { output += chunk; });
  child.stderr.on('data', (chunk) => { output += chunk; });
  const base = `http://127.0.0.1:${port}`;
  for (let attempt = 0; attempt < MAX_TRIES; attempt += 1) {
    const answer = await fetch(`${base}/api/marca`).catch(() => null);
    if (answer?.ok) break;
    if (attempt === MAX_TRIES - 1) throw new Error(`o painel não respondeu: ${output}`);
    await wait(TRY_MS);
  }
  real = await (await fetch(`${base}/api/configuracoes`)).json();
}, 60000);

afterAll(async () => {
  child?.kill();
  if (dir) await rm(dir, { recursive: true, force: true });
});

describe('busca sobre o catálogo real', () => {
  it('porta traz Porta do painel antes de Portão repetido no catálogo real', () => {
    const result = searchSettings(real, 'porta');
    expect(result.groups[0].name).toBe('Painel e projeto');
    expect(result.groups[0].essential[0].chave).toBe('main.panel_port');
    const conducao = result.groups.findIndex((group) => group.name === 'Condução');
    expect(conducao).toBeGreaterThan(0);
    const voltas = result.groups[conducao].advanced.find((item) => item.subgroup === 'Voltas');
    expect(voltas.keys.map((key) => key.chave)).toContain('loops.limits.portao-repetido');
  });

  it('rodadas abre em Revisões e cada resultado tem todas as palavras', () => {
    const result = searchSettings(real, 'rodadas');
    expect(result.groups[0].name).toBe('Revisões');
    for (const key of result.groups.flatMap((group) => group.keys)) {
      expect(fold(`${key.rotulo} ${key.chave} ${key.ajuda} ${key.categoria} ${key.subgrupo ?? ''}`)).toContain('rodada');
    }
  });

  it('fuso horario não acha nada no catálogo real', () => {
    expect(searchSettings(real, 'fuso horario').total).toBe(0);
  });

  it('toda chave do catálogo real é achada pela própria chave', () => {
    for (const key of real.chaves) {
      const found = searchSettings(real, key.chave).groups.flatMap((group) => group.keys.map((item) => item.chave));
      expect(found, key.chave).toContain(key.chave);
    }
  });
});
