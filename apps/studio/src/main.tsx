import '@fontsource-variable/geist';
import '@fontsource/geist-mono/400.css';
import '@fontsource/geist-mono/500.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { initObaWasm } from './oba-wasm';
import './site.css';
import './studio.css';

async function boot() {
  await initObaWasm();
  const { App } = await import('./App');
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void boot();
