import tailwindcss from '@tailwindcss/vite';
import react, { reactCompilerPreset } from '@vitejs/plugin-react';
import babel from '@rolldown/plugin-babel';
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { installable } from './web-app/plugin.ts';

// The form preview shows the public registration page itself.
mkdirSync(new URL('./public', import.meta.url), { recursive: true });
copyFileSync(new URL('../docs/register.html', import.meta.url), new URL('./public/register.html', import.meta.url));

// Printed lists name the program and its version.
const version = process.env.VITE_APP_VERSION
  ?? (JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { version: string }).version;

// `vite build --mode web` makes the demo on the website (see docs/demo);
// `vite build --mode app` the web app, which keeps real data and is not published.
export default defineConfig(({ mode }) => ({
  plugins: [react(), babel({ presets: [reactCompilerPreset()] }), tailwindcss(), mode === 'app' && installable()],
  ...(mode === 'web' && {
    base: './',
    resolve: { alias: { '@tauri-apps/api/core': fileURLToPath(new URL('./src/lib/web.ts', import.meta.url)) } },
    build: { outDir: '../docs/demo', emptyOutDir: true },
  }),
  ...(mode === 'app' && {
    base: './',
    resolve: { alias: { '@tauri-apps/api/core': fileURLToPath(new URL('./src/lib/webApp.ts', import.meta.url)) } },
    build: { outDir: 'dist-web', emptyOutDir: true },
  }),
  clearScreen: false,
  define: { 'import.meta.env.VITE_APP_VERSION': JSON.stringify(version) },
  server: { port: 1420, strictPort: true },
}));
