import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

const api = process.env.PAINEL_API;

const proxy = api
  ? {
      '/api': { target: api, ws: true },
      '/arquivos': { target: api },
    }
  : undefined;

export default defineConfig({
  plugins: [react()],
  server: { proxy, fs: { allow: ['.', '../../docs/estudos'] } },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    modulePreload: { polyfill: false },
    assetsInlineLimit: 0,
  },
  test: { environment: 'jsdom', globals: false, css: { include: [/(tokens|app)\.css(\?|$)/, /data-table\.module\.css(\?|$)/, /\.module\.css\?raw$/] } },
});
