// The language packs the checks read: the app's and the web pages'.
import { join } from 'node:path';
import { app, files } from './lib';

export type Pack = Record<string, string>;

function flatten(value: unknown, at: string, out: Pack) {
  if (typeof value === 'string') out[at] = value;
  else if (value && typeof value === 'object') for (const [k, v] of Object.entries(value)) flatten(v, at ? `${at}.${k}` : k, out);
  return out;
}

/** The languages of S20: 29 from its list, 6 added with Swiss-Manager 2026. */
export const LANGUAGES = `zh zh-Hant en ru de fr es ar hi it pt-BR pl uk nl cs hu tr ja ko vi id el sv ro sr-Latn bg mn-Cyrl kk fa kmr uz af ky tg tk`.split(' ');

/** Packs by set ("app", "pages/site", …) and language code. */
export async function packs(): Promise<Record<string, Record<string, Pack>>> {
  const sets: Record<string, Record<string, Pack>> = { app: {} };
  for (const file of files(join(app, 'src/locales'), /\.ts$/)) {
    const module = (await import(file)) as Record<string, unknown>;
    // A language's words may lie in more than one file of its name.
    flatten(Object.values(module)[0], '', (sets.app![file.match(/([^/\\]+)\.ts$/)![1]!] ??= {}));
  }
  for (const file of files(join(app, 'pages'), /^.*strings\.ts$/)) {
    const { STRINGS } = (await import(file)) as { STRINGS: Record<string, unknown> };
    const name = `pages/${file.split(/[/\\]/).at(-2)}`;
    sets[name] = Object.fromEntries(Object.entries(STRINGS).map(([code, text]) => [code, flatten(text, '', {})]));
  }
  return sets;
}
