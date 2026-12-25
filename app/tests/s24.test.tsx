// S24, the FIDE compliance table.
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { translator } from '../src/lib/i18n';
import { CHECKED, RULES } from '../src/lib/rules';
import { About } from '../src/views/extras/About';
import { badRows, report, untested } from '../scripts/compliance';

const config = JSON.parse(readFileSync(new URL('../../crates/core/data/fide-compliance.json', import.meta.url), 'utf8')) as { rows: { clause: string; effective: string | null }[] };

test('S24 T02 About shows the rule versions of the config file', () => {
  const t = translator('zh');
  const html = renderToStaticMarkup(<About t={t} onClose={() => {}} />);
  for (const { clause, effective } of config.rows) {
    expect(html).toMatch(new RegExp(`<bdi>${clause.replace(/\./g, '\\.')}</bdi></td><td>[^<]*(<!-- -->[^<]*)*</td><td>${effective ?? t('abUnverified')}</td>`));
  }
  expect(html).toContain(t('abLead'));
  expect(html).toContain(t('abChecked', CHECKED));
  expect(html).not.toContain('FIDE 认证');
});

test('S24-N01 every row cites a case that some spec defines', () => {
  expect(badRows(RULES)).toEqual([]);
  const rule = { ...RULES[0]!, cases: [] };
  expect(badRows([rule])).toEqual(['C.04.1: no case']);
  expect(badRows([{ ...rule, cases: ['S04 T999'] }])).toEqual(['C.04.1: S04 T999 is in no spec']);
});

test('S24 T01 the compliance job runs the checks of section 3 and writes a report', () => {
  const job = readFileSync(new URL('../../.github/workflows/compliance.yml', import.meta.url), 'utf8');
  for (const step of ['cargo test --release -p op-core', 'bun test tests pages', 'playwright test --project=window', 's24_b01', '--test fide_c07_exercises', '--test s19_scale -- --ignored', 'S24_EVENTS', 'bun run compliance', 'GITHUB_STEP_SUMMARY']) expect(job).toContain(step);
  expect(report().failed).toBe(false);
  expect(report().text).toContain('| C.07 | 2026-03-01 |');
});

test('the comparison of cited numbers with test names finds a gap', () => {
  expect(untested([{ ...RULES[0]!, cases: ['S04 T03', 'S04 T06'] }], (id) => id === 'S04 T03').map((m) => m.id)).toEqual(['S04 T06']);
});

// S16 T04 (Dubov, Burstein and Lim against FIDE's examples) has no test, as those systems are not written.
test.todo('S24 T03 every case number cited in the table is in the test code', () => {});
