// Which cases of the specs have no automated test named after them and no entry
// in tests/manual. A case counts when a test's title, or a Rust test function's
// name, carries its number; it says nothing about whether the test passes.
//
//   bun run cases            a line a spec
//   bun run cases S04 S12    every number of those specs that is not covered
import { join } from 'node:path';
import { app, files, ids, read, readData, root, type Cases } from './lib';

const cases = readData<Cases>('cases.json');
const owners = new Map<string, string[]>();
for (const [spec, { detail, earlier }] of Object.entries(cases)) for (const id of [...detail, ...earlier]) owners.set(id, [...(owners.get(id) ?? []), spec]);

const covered = { auto: new Set<string>(), manual: new Set<string>() };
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

const asked = process.argv.slice(2);
const total = { all: 0, auto: 0, manual: 0 };
for (const [spec, { detail, earlier }] of Object.entries(cases)) {
  if (asked.length && !asked.includes(spec)) continue;
  const all = [...detail, ...earlier];
  const auto = all.filter((id) => covered.auto.has(`${spec} ${id}`));
  const manual = all.filter((id) => !auto.includes(id) && covered.manual.has(`${spec} ${id}`));
  const missing = all.filter((id) => !auto.includes(id) && !manual.includes(id));
  total.all += all.length;
  total.auto += auto.length;
  total.manual += manual.length;
  const newly = missing.filter((id) => detail.includes(id)).length;
  console.log(`${spec}: ${all.length} cases, ${auto.length} automated, ${manual.length} manual, ${missing.length} without either (${newly} of them in 测试明细)`);
  if (asked.length) console.log(`  ${missing.join(' ')}`);
}
console.log(`all: ${total.all} cases, ${total.auto} automated, ${total.manual} manual, ${total.all - total.auto - total.manual} without either`);
