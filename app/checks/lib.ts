// Shared by the extractor, the global checks and the report.
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

export const app = join(import.meta.dir, '..');
export const root = join(app, '..');
export const data = join(import.meta.dir, 'spec');

export const read = (path: string) => readFileSync(path, 'utf8');
export const readData = <T>(name: string) => JSON.parse(read(join(data, name))) as T;

/** Every file under `dir` whose name matches. */
export function files(dir: string, name = /./): string[] {
  if (!existsSync(dir)) return [];
  if (statSync(dir).isFile()) return [dir];
  return readdirSync(dir)
    .filter((f) => !['node_modules', 'dist', 'target'].includes(f))
    .flatMap((f) => files(join(dir, f), name))
    .filter((f) => name.test(f));
}

export const CASE = String.raw`S\d{2}-[A-Z]\d+|T-[A-Z0-9]+(?:-[A-Z0-9]+)*|T\d+[A-Z]?`;

/** The names of the example players in the spec, and the letters and marks it writes for a value. */
const NAMES = /张三|李四|王五|赵六|周七|Player\d+|xxx|<[^<>]*>|(?<![A-Za-z])[ABKLNXYk](?![A-Za-z])/g;

/**
 * A UI message as G-01 compares it: placeholders, numbers and example names all
 * become one mark.
 */
export const normal = (text: string) =>
  text.replace(/\{[^{}]*\}/g, '§').replace(NAMES, '§').replace(/\d+(?:[.:\-]\d+)*½?|½/g, '§').replace(/§+/g, '§').trim();

export const hash = (text: string) => createHash('sha256').update(normal(text)).digest('hex').slice(0, 16);

export type Cases = Record<string, { detail: string[]; earlier: string[] }>;

/** "T01–T14", "T-F2, T-F3", "S01-N01、N02": every id the text names. */
export function ids(text: string): string[] {
  const found = new Set<string>();
  const one = new RegExp(String.raw`(?<![A-Za-z0-9-])(${CASE})(?:\s*[–~～至]\s*(${CASE}))?(?![A-Za-z0-9])`, 'g');
  for (const [, from, to] of text.matchAll(one)) {
    const [a, b] = [from!, to].map((id) => id?.match(/^(.*?)(\d+)$/));
    if (a && b && a[1] === b[1]) {
      for (let n = +a[2]!; n <= +b[2]!; n++) found.add(a[1] + String(n).padStart(a[2]!.length, '0'));
    } else {
      found.add(from!);
      if (to) found.add(to);
    }
  }
  return [...found];
}
