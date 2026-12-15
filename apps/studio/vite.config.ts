import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const obaWasm = fileURLToPath(new URL('./src/oba-wasm.ts', import.meta.url));
const gallery = fileURLToPath(new URL('../../gallery', import.meta.url));

export default defineConfig({
  base: './',
  plugins: [
    react(),
    {
      name: 'watch-gallery',
      configureServer(server) {
        server.watcher.add(gallery);
      },
    },
  ],
  resolve: {
    alias: {
      'open-bot-avatar/materials/fluffy': obaWasm,
      'open-bot-avatar/materials/glass': obaWasm,
      'open-bot-avatar/materials/matte': obaWasm,
      'open-bot-avatar/materials/metal': obaWasm,
      'open-bot-avatar/dom': obaWasm,
      'open-bot-avatar': obaWasm,
    },
  },
  optimizeDeps: {
    exclude: ['@orbiq-one/bot-mascot-wasm'],
  },
  server: {
    fs: {
      allow: ['../..'],
    },
  },
});
