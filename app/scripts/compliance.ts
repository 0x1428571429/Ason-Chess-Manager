// S24: the compliance table against the specs' case numbers and the tests.
//   bun run compliance            prints the report; fails when a row is wrong
// The long checks of section 3 run in .github/workflows/compliance.yml.
import { cases, covered } from '../checks/covered';
import { RULES, CHECKED, type Rule } from '../src/lib/rules';

/** `S04 T03` is defined when S04's list of cases has T03. */
const defined = (id: string) => {
  const [spec, number] = id.split(' ') as [string, string];
  return [...(cases[spec]?.detail ?? []), ...(cases[spec]?.earlier ?? [])].includes(number);
};

/** S24-N01: rows without a case, or citing a number no spec defines. */
export const badRows = (rows: Rule[]) => rows.flatMap((row) => {
  if (!row.cases.length) return [`${row.clause}: no case`];
  return row.cases.filter((id) => !defined(id)).map((id) => `${row.clause}: ${id} is in no spec`);
});

/** S24 T03: cited cases that no test is named after. */
export const untested = (rows: Rule[], has = (id: string) => covered.auto.has(id)) =>
  rows.flatMap((row) => row.cases.filter((id) => !has(id)).map((id) => ({ row, id })));

export function report() {
  const missing = untested(RULES);
  const bad = badRows(RULES);
  const failed = bad.length > 0 || missing.some(({ row }) => row.supported !== false);
  const lines = [
    `# FIDE compliance (table checked ${CHECKED})`, '',
    '| Rule | In force from | Cases | Without a test |', '|---|---|---|---|',
    ...RULES.map((row) => `| ${row.clause}${row.supported === false ? ' (not implemented)' : ''} | ${row.effective ?? 'not verified'} | ${row.cases.length} | ${missing.filter((m) => m.row === row).map((m) => m.id).join(', ')} |`),
    '', ...bad, failed ? 'Result: FAILED' : missing.length ? 'Result: passed for what is implemented; gaps above' : 'Result: passed',
  ];
  return { text: lines.join('\n'), failed };
}

if (import.meta.main) {
  const { text, failed } = report();
  console.log(text);
  process.exit(failed ? 1 : 0);
}
