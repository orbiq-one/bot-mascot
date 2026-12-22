import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const obaWasm = fileURLToPath(new URL('./src/oba-wasm.ts', import.meta.url));
const gallery = fileURLToPath(new URL('../../gallery', import.meta.url));

const skill = fileURLToPath(new URL('../../skills/bot-mascot', import.meta.url));

/** The agent skill and the design guide it refers to as one file, for agents that are given a link. */
function skillText(): string {
  const guide = 'references/design-prompt.md';
  return [
    readFileSync(`${skill}/SKILL.md`, 'utf8').trimEnd(),
    `\n\n---\n\nThe rest of this file is \`${guide}\`, which the skill above refers to.\n\n---\n\n`,
    readFileSync(`${skill}/${guide}`, 'utf8'),
  ].join('');
}

export default defineConfig({
  base: './',
  plugins: [
    react(),
    {
      name: 'skill-text',
      configureServer(server) {
        server.middlewares.use('/skill.txt', (_req, res) => {
          res.setHeader('Content-Type', 'text/plain; charset=utf-8');
          res.end(skillText());
        });
      },
      generateBundle() {
        this.emitFile({ type: 'asset', fileName: 'skill.txt', source: skillText() });
      },
    },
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
      'open-bot-avatar/materials/soft': obaWasm,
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
