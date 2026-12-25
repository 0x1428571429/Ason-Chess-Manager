// Which case numbers have an automated test named after them, or an entry in
// tests/manual. Shared by `bun run cases` and `bun run compliance` (S24).
import { join } from 'node:path';
import { app, files, ids, read, readData, root, type Cases } from './lib';

export const cases = readData<Cases>('cases.json');
const owners = new Map<string, string[]>();
for (const [spec, { detail, earlier }] of Object.entries(cases)) for (const id of [...detail, ...earlier]) owners.set(id, [...(owners.get(id) ?? []), spec]);

export const covered = { auto: new Set<string>(), manual: new Set<string>() };
/** A number several specs use (T01) means the one the title or the file names. */
function take(into: Set<string>, text: string, file: string) {
  const spec = (text.match(/S\d\d(?!-)/) ?? read(file).split('\n', 5).join(' ').match(/S\d\d/) ?? file.match(/s\d\d(?=\.md)/i))?.[0]?.toUpperCase();
  // "S05-T07" is T07 of S05; only N, B and E cases carry the spec in their number.
  for (const id of ids(text.replace(/(S\d\d)-(?=T)/g, '$1 '))) {
    const of = owners.get(id);
    if (!of) continue;
    const at = of.length === 1 ? of[0]! : of.includes(spec ?? '') ? spec! : null;
    if (at) into.add(`${at} ${id}`);
  }
}

for (const file of [...files(join(app, 'e2e'), /\.spec\.ts$/), ...files(join(app, 'tests'), /\.test\.tsx?$/), ...files(join(app, 'pages'), /\.test\.tsx?$/)]) {
  for (const [, , title] of read(file).matchAll(/(?<![.\w])(?:test|it|describe)(?:\.describe)?\(\s*(['"`])((?:\\.|(?!\1).)*)\1/g)) take(covered.auto, title!, file);
}
// Rust: `fn s02_n01_…`, `fn t_c_63_…`, `fn t05_…`.
for (const file of [...files(join(root, 'crates'), /\.rs$/), ...files(join(app, 'src-tauri'), /\.rs$/)]) {
  for (const [, name] of read(file).matchAll(/#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn (\w+)/g)) {
    const found = name!.match(/^(?:s\d\d_[a-z]\d+|t_(?:[a-z]+\d*_)*\d+[a-z]?|t_?[a-z]*\d+)(?=_|$)/)?.[0];
    if (found) take(covered.auto, found.toUpperCase().replaceAll('_', '-'), file);
  }
}
for (const file of files(join(root, 'tests/manual'), /\.md$/)) {
  for (const line of read(file).split('\n')) if (/^\s*[-*]|^\|/.test(line)) take(covered.manual, line, file);
}
