// The global cases of the spec, G-01 to G-07 (section 14.4 and 14.9).
// `bun run checks` runs all of them, `bun run checks G-02 G-07` some.
// G-01 to G-04 have a backlog in baseline/ (see baseline.ts): anything new fails
// the build. `bun run checks:prune` takes the fixed items off it.
//
// G-01, G-04, G-05 and G-06 are about the requirements document and read the
// data `extract.ts` made from it; run that again when the document changes.
import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { compare, prune } from './baseline';
import { packs, LANGUAGES } from './locales';
import { app, data, files, hash, read, readData, root, type Cases } from './lib';

const all = await packs();
const tests = [...files(join(app, 'e2e'), /\.tsx?$/), ...files(join(app, 'tests'), /\.tsx?$/), ...files(join(app, 'pages'), /\.test\.tsx?$/)]
  // The checks' own tests assert no message of the app.
  .filter((f) => !f.endsWith('checks.test.ts'))
  .map(read)
  .join('\n');

/** UI messages of the specs that no language pack has word for word. */
function g01() {
  const quotes = readData<Record<string, string[]>>('quotes.json');
  const local = join(data, 'local-text.json');
  const texts = existsSync(local) ? readData<Record<string, string>>('local-text.json') : {};
  // 14.9 allows this list and no other: quoted words that are not UI text.
  const excluded = new Set(read(join(import.meta.dir, 'g01-exclude.txt')).split('\n').map((l) => l.split(' ').slice(0, 2).join(' ')));
  const known = new Set(Object.values(all).flatMap((set) => Object.values(set.zh ?? {}).map(hash)));
  return Object.entries(quotes).flatMap(([spec, list]) =>
    list.filter((h) => !known.has(h) && !excluded.has(`${spec} ${h}`)).map((h) => `${spec} ${h}${texts[h] ? ` “${texts[h]}”` : ''}`),
  );
}

/** Every language of S20 has every key of zh-CN, with no empty value. */
function g02() {
  return Object.entries(all).flatMap(([set, languages]) => {
    const keys = Object.keys(languages.zh!);
    return LANGUAGES.flatMap((code) => {
      const pack = languages[code];
      if (!pack) return [`${set}: no ${code}`];
      const missing = keys.filter((k) => !pack[k]?.trim());
      const extra = Object.keys(pack).filter((k) => !(k in languages.zh!));
      return [...missing.map((k) => `${set}: ${code} has no ${k}`), ...extra.map((k) => `${set}: ${code} has ${k}, zh has not`)];
    });
  });
}

/**
 * Every message is asserted by some test. A message is an error of the core, a
 * key that says confirm, error or warn, or a zh value that is a sentence.
 */
function g03() {
  const errors = read(join(root, 'crates/core/src/lib.rs')).match(/pub enum Error \{([\s\S]*?)\n\}/)![1]!;
  const codes = new Set([...errors.matchAll(/^ {4}([A-Z]\w+),/gm)].map(([, n]) => n![0]!.toLowerCase() + n!.slice(1)));
  const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  // The website is prose about the app, with no prompt in it; G-01 and G-07 still read it.
  const sets = Object.entries(all).filter(([set]) => set !== 'pages/site');
  return sets.flatMap(([set, { zh }]) =>
    Object.entries(zh!)
      .filter(([key, value]) => codes.has(key) || /confirm|error|warn/i.test(key) || /[。！？]|\?$/.test(value))
      .filter(([key, value]) => {
        const text = value.split(/\{\w+\}/).map(escape).join(`[^'"\`\\n]{0,40}?`);
        const byKey = `\\bzh\\.${escape(key)}\\b|\\bzh\\[['"]${escape(key)}['"]\\]|\\bt\\(['"]${escape(key)}['"]`;
        return !new RegExp(`${text}|${byKey}`).test(tests);
      })
      .map(([key, value]) => `${set === 'app' ? '' : `${set}: `}${key} “${value}”`),
  );
}

/** Each case of the specs says what it needs to (14.1, 14.2). */
function g04() {
  // 14.6 says these two stand: T13's word is in its input, and T-Q-01 was
  // taken apart into the 156 cases of 8.1.
  const settled = new Set(['S02 T13', 'S34 T-Q-01']);
  return readData<{ spec: string; id: string; problem: string }[]>('incomplete.json')
    .filter((c) => !settled.has(`${c.spec} ${c.id}`))
    .map((c) => `${c.spec} ${c.id}: ${c.problem}`);
}

/** Every case a proof column names is defined. */
function g05() {
  const cases = readData<Cases>('cases.json');
  const has = (spec: string, id: string) => !!cases[spec] && (cases[spec].detail.includes(id) || cases[spec].earlier.includes(id));
  const anywhere = (id: string) => Object.keys(cases).some((spec) => has(spec, id));
  return readData<{ from: string; spec: string; id: string }[]>('proofs.json')
    .filter(({ spec, id }) => {
      if (/^S\d\d-/.test(id)) return !has(id.slice(0, 3), id);
      // T01 is a different case in every spec: the one of the spec written
      // before it, or of any spec when the row names none (G-05 asks no more).
      if (/^T\d/.test(id) && spec) return !has(spec, id);
      return !anywhere(id);
    })
    .map(({ from, spec, id }) => `${from}: ${spec} ${id} is not defined`);
}

/** Every kind of problem in S34 has a case, and every prompt all three. */
function g06() {
  const s34 = readData<{ prompts: { id: string; n: boolean; b: boolean; e: boolean }[]; issues: { id: string; covered: boolean }[] }>('s34.json');
  return [
    ...s34.issues.filter((q) => !q.covered).map((q) => `${q.id} has no case`),
    ...s34.prompts.filter((p) => !(p.n && p.b && p.e)).map((p) => `${p.id} lacks ${[!p.n && 'N', !p.b && 'B', !p.e && 'E'].filter(Boolean).join(' ')}`),
  ];
}

/** The old name is nowhere a user can see it. Addresses of the repository are not. */
function g07() {
  const seen = [
    ...files(join(app, 'src'), /\.(tsx?|html|css)$/),
    ...files(join(app, 'pages'), /(?<!\.test)\.(tsx?|html)$/),
    join(app, 'index.html'),
    join(app, 'src-tauri/tauri.conf.json'),
    join(app, 'src-tauri/Cargo.toml'),
    ...files(join(app, 'src-tauri/src'), /\.rs$/),
    ...files(join(root, 'crates/core/src'), /\.rs$/),
    ...files(join(root, 'crates/web/src'), /\.rs$/),
  ];
  return seen.flatMap((file) =>
    read(file)
      .split('\n')
      .flatMap((line, i) => (/(?<![/\w])(open[- ]swiss[- ]manager)/i.test(line) ? [`${file.slice(root.length + 1)}:${i + 1}`] : [])),
  );
}

const CHECKS = { 'G-01': g01, 'G-02': g02, 'G-03': g03, 'G-04': g04, 'G-05': g05, 'G-06': g06, 'G-07': g07 };

// What names a failure in a baseline: the line without the text it quotes,
// which for G-01 only a checkout that ran extract.ts has.
const BACKLOG: Record<string, (line: string) => string> = {
  'G-01': (line) => line.split(' ').slice(0, 2).join(' '),
  'G-02': (line) => line,
  'G-03': (line) => line.split(' “')[0]!,
  'G-04': (line) => line,
};

const args = process.argv.slice(2);
const pruning = args.includes('--prune');
const asked = args.filter((a) => a !== '--prune');
let failed = 0;
for (const [id, check] of Object.entries(CHECKS)) {
  if (asked.length && !asked.includes(id)) continue;
  const failures = check();
  const item = BACKLOG[id];
  if (!item) {
    console.log(`${failures.length ? 'FAIL' : 'pass'} ${id}${failures.length ? `: ${failures.length}` : ''}`);
    for (const line of failures) console.log(`  ${line}`);
    failed += failures.length ? 1 : 0;
    continue;
  }
  const file = join(import.meta.dir, 'baseline', `${id.replace('-', '').toLowerCase()}.txt`);
  const items = failures.map(item);
  let text = existsSync(file) ? read(file) : '';
  if (pruning && existsSync(file)) {
    text = prune(items, text);
    writeFileSync(file, text);
  }
  const { size, fresh, fixed } = compare(items, text);
  const bad = fresh.length + fixed.length;
  console.log(`${bad ? 'FAIL' : 'pass'} ${id} (baseline ${size}${bad ? `, ${fresh.length} new, ${fixed.length} fixed` : ''})`);
  for (const line of failures) if (fresh.includes(item(line))) console.log(`  new: ${line}`);
  for (const line of fixed) console.log(`  fixed, take it out with \`bun run checks:prune\`: ${line}`);
  failed += bad ? 1 : 0;
}
process.exit(failed ? 1 : 0);
