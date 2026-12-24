// Turns an export of the requirements document into the data the global checks
// read, since CI cannot read the document. Takes a folder with `toc.md` and
// `S01.md` to `S34.md`, tables as `| a | b` lines:
//
//   bun checks/extract.ts <folder>
//
// The document's words are not committed (the repository is public): UI
// messages are stored as hashes, and `spec/local-text.json`, which git ignores,
// keeps their text on this computer so that G-01 can show it.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { CASE, data, hash, ids, read, type Cases } from './lib';

const folder = process.argv[2];
if (!folder) throw new Error('usage: bun checks/extract.ts <folder of toc.md and S01.md to S34.md>');

const SPECS = Array.from({ length: 34 }, (_, i) => `S${String(i + 1).padStart(2, '0')}`);
const whole = new RegExp(`^(?:${CASE})$`);
/** Words a result may not rest on (14.2), leaving out other words spelt with 等. */
const BANNED = /正确|正常|合理|友好|清楚|明显|适当|尽量|相应|(?<![相同平高低中优均对])等(?![级于待同分次价号])/g;

/** What follows the arrow; a case written without one is a result throughout. */
const expected = (text: string) => (text.includes('→') ? text.slice(text.indexOf('→') + 1) : text);

type Row = { cells: string[]; head: string[]; detail: boolean; heading: string };

function rows(text: string): Row[] {
  const out: Row[] = [];
  let head: string[] | null = null;
  let heading = '';
  let detail = 0;
  for (const line of text.split('\n')) {
    const marks = line.match(/^(#+) /)?.[1]!.length;
    if (marks) {
      heading = line.slice(marks + 1);
      if (heading.includes('测试明细')) detail = marks;
      else if (marks <= detail) detail = 0;
    }
    if (!line.startsWith('|')) {
      head = null;
      continue;
    }
    const cells = line.replace(/^\||\|\s*$/g, '').split('|').map((c) => c.trim());
    if (cells.every((c) => /^:?-*:?$/.test(c))) continue;
    if (!head) head = cells;
    else out.push({ cells, head, detail: detail > 0, heading });
  }
  return out;
}

const cases: Cases = {};
const quotes: Record<string, string[]> = {};
const texts: Record<string, string> = {};
const incomplete: { spec: string; id: string; problem: string }[] = [];
const prompts: { id: string; n: boolean; b: boolean; e: boolean }[] = [];
const issues = new Set<string>();
const covered = new Set<string>();

for (const spec of [...SPECS, 'toc']) {
  const text = read(join(folder, `${spec}.md`));
  const detail = new Set<string>();
  const earlier = new Set<string>();
  const rewritten = new Set<string>();
  const vague: Record<string, string> = {};
  for (const { cells, head, detail: inDetail } of rows(text)) {
    const first = cells[0] ?? '';
    // S34 8.1: one row a prompt, and a case in each of the three columns.
    if (spec === 'S34' && inDetail && head[0] === '提示' && /^P\d+$/.test(first)) {
      const [n, b, e] = [1, 2, 3].map((i) => !!cells[i]);
      prompts.push({ id: first, n: n!, b: b!, e: e! });
      for (const kind of ['N', 'B', 'E']) detail.add(`T-Q-${first}-${kind}`);
      continue;
    }
    if (spec === 'S34' && head[0] === '问题' && /^Q\d+$/.test(first) && cells[1]) covered.add(first);
    // 8.2 and 8.4: the problem a case is for is named in the row or its number.
    if (spec === 'S34' && inDetail && head[0] === '编号') for (const [q] of (cells[1] ?? '').matchAll(/Q\d+/g)) covered.add(q);
    if (!head[0]?.includes('编号')) continue;
    const named = first.split(/[、,，/]\s*/).filter((id) => whole.test(id));
    if (!named.length) continue;
    for (const id of named) {
      (inDetail ? detail : earlier).add(id);
      // The result column: the one named for it, else the row minus its number.
      const at = head.findIndex((h) => h.includes('预期'));
      const result = (at >= 0 ? cells[at] ?? '' : expected(cells.slice(1).join(' '))).replace(/“[^”]*”|「[^」]*」/g, '');
      const words = [...new Set(result.match(BANNED))];
      if (inDetail) rewritten.add(id);
      if (words.length) vague[id] = words.join('、');
      else if (inDetail) delete vague[id];
      // A new case has all five (14.1); a rewrite of an old one only its result.
      if (inDetail && head.some((h) => h.includes('操作'))) {
        const missing = ['输入', '操作', '预期', '方式'].filter((h) => !cells[head.findIndex((x) => x.includes(h))]);
        if (missing.length) incomplete.push({ spec, id, problem: `no ${missing.join('、')}` });
      }
    }
  }
  if (spec === 'S34') {
    for (const [q] of text.matchAll(/(?<![A-Za-z0-9-])Q\d{2}(?!\d)/g)) issues.add(q);
    // A case numbered after its problem: T-Q-23 is Q45's, named in its heading.
    if (/新增的 Q45/.test(text) && detail.has('T-Q-23-N')) covered.add('Q45');
  }
  // Cases written as paragraphs: "T03 … → …", and in a 测试明细 section several
  // on a line, "…：T-Q-24-N …；T-Q-24-B …".
  let depth = 0;
  for (const line of text.split('\n')) {
    const marks = line.match(/^(#+) /)?.[1]!.length;
    if (marks) depth = line.includes('测试明细') ? marks : marks <= depth ? 0 : depth;
    if (marks || line.startsWith('|')) continue;
    // Outside those, only a line that lists cases: it starts with one, or with "测试：".
    const listed = depth > 0 || new RegExp(`^(?:(?:${CASE})[\\s：]|(?:测试|验收)[^：]{0,8}：)`).test(line);
    if (!listed) continue;
    const at = new RegExp(`(?:^|[：；。]\\s*)(${CASE})(?:\\s|：)`, 'g');
    for (const match of line.matchAll(at)) {
      const id = match[1]!;
      if (depth) detail.add(id);
      else earlier.add(id);
      if (spec === 'S34') for (const [q] of line.matchAll(/Q\d{2}/g)) covered.add(q);
      const result = expected(line.slice(match.index).split('；')[0]!).replace(/“[^”]*”|「[^」]*」/g, '');
      const words = [...new Set(result.match(BANNED))];
      // A rewrite (14.6) replaces what the old case said.
      if (depth && line.includes('改写')) {
        rewritten.add(id);
        delete vague[id];
      }
      if (words.length && (depth || !rewritten.has(id))) vague[id] = words.join('、');
    }
  }
  for (const [id, words] of Object.entries(vague)) incomplete.push({ spec, id, problem: `the result says ${words}` });
  // A rewrite replaces the old row, so an id is listed once.
  cases[spec] = { detail: [...detail].sort(), earlier: [...earlier].filter((id) => !detail.has(id)).sort() };
  if (spec === 'toc') continue;
  const found = new Set<string>();
  for (const [, a, b] of text.matchAll(/“([^“”\n]*)”|「([^「」\n]*)」/g)) {
    const quote = (a ?? b)!;
    if (!/[\u4e00-\u9fff]/.test(quote)) continue;
    found.add(hash(quote));
    texts[hash(quote)] = quote;
  }
  quotes[spec] = [...found].sort();
}

/** G-05: the ids the proof columns name, with the spec written before each. */
const proofs: { from: string; spec: string; id: string }[] = [];
function proof(from: string, cell: string) {
  let spec = '';
  for (const part of cell.split(/(?=S\d{2}(?!-))/)) {
    spec = part.match(/^S\d{2}(?!-)/)?.[0] ?? spec;
    for (const id of ids(part)) proofs.push({ from, spec, id });
  }
}
let section = '';
let head: string[] | null = null;
for (const line of read(join(folder, 'toc.md')).split('\n')) {
  section = line.match(/^## (\d+)\./)?.[1] ?? section;
  if (!line.startsWith('|')) {
    head = null;
    continue;
  }
  const cells = line.replace(/^\||\|\s*$/g, '').split('|').map((c) => c.trim());
  if (!head) head = cells;
  else if (['10', '11', '12'].includes(section)) {
    const at = head.findIndex((h) => h.includes('证明'));
    if (at >= 0) proof(`§${section} ${cells[0]}`, cells[at] ?? '');
  }
}
// S34 section 3: the problem list, whose last column names the specs and cases.
for (const { cells, head } of rows(read(join(folder, 'S34.md')))) {
  const at = head.findIndex((h) => h.includes('证明用例') || h === '规格');
  if (at >= 0 && /^Q\d+$/.test(cells[0] ?? '')) proof(`S34 §3 ${cells[0]}`, cells[at] ?? '');
}

const save = (name: string, value: unknown) => writeFileSync(join(data, name), `${JSON.stringify(value, null, 1)}\n`);
save('cases.json', cases);
save('quotes.json', quotes);
save('incomplete.json', incomplete);
save('proofs.json', proofs);
save('s34.json', { prompts, issues: [...issues].sort().map((id) => ({ id, covered: covered.has(id) })) });
save('local-text.json', texts);

const count = (k: 'detail' | 'earlier') => Object.values(cases).reduce((n, c) => n + c[k].length, 0);
console.log(`cases: ${count('detail')} in 测试明细, ${count('earlier')} others; messages: ${Object.keys(texts).length}; prompts: ${prompts.length}; problems: ${issues.size}; proof ids: ${proofs.length}`);
for (const [spec, c] of Object.entries(cases)) process.stdout.write(`${spec} ${c.detail.length}+${c.earlier.length}; `);
console.log();
