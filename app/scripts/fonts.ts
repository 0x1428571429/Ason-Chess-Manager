// The Noto fonts the printed page is set in (S13 F2, OFL 1.1: public/LICENSES).
// Too big for the repository: fetched from the pinned addresses of
// fonts/sources.json into public/fonts, every file checked against its SHA-256.
// The CJK fonts come as variable files; the weights printed are made from them.
//
//   bun run fonts            fetch and make what is missing or wrong
//   bun run fonts --check    only say whether everything is there
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import sources from '../fonts/sources.json' with { type: 'json' };
import { instance } from './fonts/instance.ts';

const app = join(import.meta.dirname, '..');
export const FONT_DIR = join(app, 'public/fonts');
const CACHE = join(app, 'fonts/cache');

const hash = (data: Buffer) => createHash('sha256').update(data).digest('hex');
const right = (path: string, sha256: string) => existsSync(path) && hash(readFileSync(path)) === sha256;

/** Fonts a build needs that are not there, or are not the pinned ones. */
export function missingFonts(): string[] {
  return [...sources.fonts, ...sources.instances].filter((f) => !right(join(FONT_DIR, f.file), f.sha256)).map((f) => f.file);
}

function write(path: string, data: Buffer, sha256: string, what: string) {
  const found = hash(data);
  if (found !== sha256) throw new Error(`${what}: SHA-256 is ${found}, expected ${sha256}`);
  writeFileSync(`${path}.part`, data);
  renameSync(`${path}.part`, path);
}

async function fetched(source: { file: string; url: string; sha256: string }, folder: string) {
  const path = join(folder, source.file);
  if (right(path, source.sha256)) return path;
  console.log(`fetching ${source.file}`);
  write(path, await download(source.url), source.sha256, source.url);
  return path;
}

/** The host answers 429 or 503 now and then; the address is pinned, so asking again is safe. */
async function download(url: string, tries = 5): Promise<Buffer> {
  for (let attempt = 1; ; attempt++) {
    try {
      const answer = await fetch(url, { signal: AbortSignal.timeout(600_000) });
      if (!answer.ok) throw new Error(`${url}: HTTP ${answer.status}`);
      return Buffer.from(await answer.arrayBuffer());
    } catch (error) {
      if (attempt === tries) throw error;
      await Bun.sleep(attempt * 5000);
    }
  }
}

async function fetchAll() {
  mkdirSync(FONT_DIR, { recursive: true });
  mkdirSync(CACHE, { recursive: true });
  for (const font of sources.fonts) await fetched(font, FONT_DIR);
  for (const made of sources.instances) {
    const path = join(FONT_DIR, made.file);
    if (right(path, made.sha256)) continue;
    const from = await fetched(sources.variable.find((v) => v.file === made.from)!, CACHE);
    console.log(`making ${made.file}`);
    write(path, instance(readFileSync(from), made.weight, made.family, made.style), made.sha256, made.file);
  }
}

if (import.meta.main) {
  if (process.argv.includes('--check')) {
    const missing = missingFonts();
    if (missing.length) {
      console.error(`Fonts missing: ${missing.join(', ')}. Run "bun run fonts" in app/.`);
      process.exit(1);
    }
  } else await fetchAll();
}
