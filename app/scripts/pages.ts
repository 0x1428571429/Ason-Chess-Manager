// Builds the pages in ../pages. The registration, results, phone and screen pages become one
// self-contained file each, because the Rust programs compile them in and the
// results page is saved and sent around; they are committed. The website is
// built into ../docs by the Pages workflow and is not.
import react, { reactCompilerPreset } from '@vitejs/plugin-react';
import babel from '@rolldown/plugin-babel';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { build, type InlineConfig } from 'vite';
import { viteSingleFile } from 'vite-plugin-singlefile';

const app = join(import.meta.dirname, '..');
const repo = join(app, '..');

const config = (page: string, outDir: string): InlineConfig => ({
  configFile: false,
  root: join(app, 'pages', page),
  base: './',
  logLevel: 'warn',
  build: { outDir, emptyOutDir: false },
  plugins: [react(), babel({ presets: [reactCompilerPreset()] })],
});

async function single(page: string, target: string) {
  const out = mkdtempSync(join(tmpdir(), 'op-page-'));
  const base = config(page, out);
  await build({ ...base, plugins: [...base.plugins!, viteSingleFile()] });
  copyFileSync(join(out, 'index.html'), join(repo, target));
  rmSync(out, { recursive: true });
  console.log(target);
}

await single('results', 'crates/core/src/results.html');
await single('register', 'docs/register.html');
await single('phone', 'app/src-tauri/src/phone.html');
await single('screen', 'app/src-tauri/src/screen.html');
await single('../member', 'app/src-tauri/src/member.html');
rmSync(join(repo, 'docs/assets'), { recursive: true, force: true });
await build(config('site', join(repo, 'docs')));
console.log('docs/index.html');
