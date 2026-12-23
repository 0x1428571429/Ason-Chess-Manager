import tailwindcss from '@tailwindcss/vite';
import react, { reactCompilerPreset } from '@vitejs/plugin-react';
import babel from '@rolldown/plugin-babel';
import { copyFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

// The form preview shows the public registration page itself.
mkdirSync(new URL('./public', import.meta.url), { recursive: true });
copyFileSync(new URL('../docs/register.html', import.meta.url), new URL('./public/register.html', import.meta.url));

// `vite build --mode web` makes the demo on the website (see docs/demo).
export default defineConfig(({ mode }) => ({
  plugins: [react(), babel({ presets: [reactCompilerPreset()] }), tailwindcss()],
  ...(mode === 'web' && {
    base: './',
    resolve: { alias: { '@tauri-apps/api/core': fileURLToPath(new URL('./src/lib/web.ts', import.meta.url)) } },
    build: { outDir: '../docs/demo', emptyOutDir: true },
  }),
  clearScreen: false,
  server: { port: 1420, strictPort: true },
}));
