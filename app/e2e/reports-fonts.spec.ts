// S13 F2 and F10 on the PDF Chrome makes of the pages the app prints: the fonts
// written into it, their widths, and the reports of F10 against their pictures.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type Page, type TestInfo } from '@playwright/test';
import sources from '../fonts/sources.json' with { type: 'json' };
import { fontFile } from './font-file';
import { CLUB, fx16, LONG, NAMES } from './fx16';
import { pdfFonts } from './pdf-fonts';
import { pdfText } from './pdf-text';
import { EXACT, golden, listed, menu, paper, print, ranked, SETTINGS, start, tab } from './reports';

test.use(SETTINGS);

/** Every font the app brings, by the name a PDF calls it. */
const shipped = () => new Map([...sources.fonts, ...sources.instances].map((f) => { const font = fontFile(f.file); return [font.name, font]; }));

const pdfOf = (page: Page) => page.pdf({ preferCSSPageSize: true, printBackground: true });

/** Sends a list of the ranking's or the pairings' menu to the printer and takes its PDF. */
async function printedPdf(page: Page, from: '排名' | '对阵', item: string) {
  await tab(page, from);
  await menu(page, item);
  await print(page);
  await paper(page);
  return pdfOf(page);
}

test('S13-N12 the ranking of FX-16 embeds Noto fonts only, with a glyph for every character', async ({ page }) => {
  const made = await ranked(fx16);
  await start(page, made);
  const pdf = await printedPdf(page, '排名', '排名表');
  const fonts = pdfFonts(pdf);
  expect(fonts.types).toEqual(['CIDFontType2', 'Type0']);
  expect(fonts.embedded).toBe(true);
  expect(fonts.drawn).toBeGreaterThan(1000);
  expect(fonts.missing).toBe(0);
  // The names of F2's table. CJK: the Chinese reader's SC has the kana too.
  for (const name of fonts.names) expect(name).toMatch(/^NotoSans(Arabic|Hebrew|Devanagari|Thai|Georgian|Armenian|Bengali|Tamil|SC|TC|JP|KR)?(-?SemiCondensed)?(-?(Regular|SemiBold|Bold))?$/);
  for (const script of ['Arabic', 'Hebrew', 'Devanagari', 'Thai', 'Georgian', 'Armenian', 'Bengali', 'Tamil', 'SC', 'KR']) {
    expect(fonts.names.join(' ')).toContain(`NotoSans${script}`);
  }
  const byName = shipped();
  expect(fonts.names.filter((n) => !byName.has(n))).toEqual([]);
  const files = fonts.names.map((n) => byName.get(n)!);
  const all = [...Object.values(NAMES).flat(), LONG, CLUB].join('');
  // The joiner Persian writes inside a word is not drawn.
  expect([...new Set(all)].filter((c) => c !== '\u200c' && !files.some((f) => f.chars.has(c.codePointAt(0)!)))).toEqual([]);
});

test('S13-N13 the ranking is set in the semi-condensed Latin font, the cross table in the condensed one', async ({ page }) => {
  for (const [item, width, widthClass] of [['排名表', 'SemiCondensed', 4], ['交叉表', 'Condensed', 3]] as const) {
    await start(page, await ranked());
    const { names } = pdfFonts(await printedPdf(page, '排名', item));
    expect(names.filter((n) => n.startsWith('NotoSans-')).every((n) => n.startsWith(`NotoSans-${width}`))).toBe(true);
    expect(names).toContain(`NotoSans-${width}`);
    // wdth 87.5 and 75, as the file itself says it.
    expect(shipped().get(`NotoSans-${width}`)!.widthClass).toBe(widthClass);
  }
});

/** Each page of a PDF drawn by the system (PDFKit), as PNGs. */
function drawn(pdf: Buffer, info: TestInfo): Buffer[] {
  const file = info.outputPath('report.pdf');
  writeFileSync(file, pdf);
  const out = execFileSync('swift', [new URL('./pdf-draw.swift', import.meta.url).pathname, file], { encoding: 'utf8' });
  return out.trim().split('\n').map((path) => readFileSync(path));
}

// The fourth report of F10, the tournament report, is S18's saved page and not
// one of the print window's lists: it is not covered here.
// One test a fixture: a second `start` on the same page would keep the first event.
for (const [fixture, name, someone] of [['FX-02@R5', 'fx02', 'Player05'], ['FX-08', 'fx08', '张三']] as const) {
  test(`S13-N23 ranking, pairings and cross table of ${fixture} are their pictures and texts`, async ({ page }, info) => {
    test.skip(!golden, 'goldens are drawn on macOS');
    test.slow();
    const made = await listed(fixture);
    await start(page, made);
    for (const [from, item, report] of [['排名', '排名表', 'ranking'], ['对阵', '对阵表（按台号）', 'pairings'], ['排名', '交叉表', 'crosstable']] as const) {
      await page.goto('/?lang=zh');
      const pdf = await printedPdf(page, from, item);
      const text = pdfText(pdf).join('\n\f\n');
      expect(text).toContain(someone);
      expect(text).toMatchSnapshot(`${name}-${report}.txt`);
      for (const [i, png] of drawn(pdf, info).entries()) expect(png).toMatchSnapshot(`${name}-${report}-${i + 1}.png`, EXACT);
    }
  });
}
