// S13: the cases of 「测试明细」 and of the typesetting rules that a browser can
// check. FX-02@R5 unless a case names another. Invented players only.
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { expect, test, type Page } from '@playwright/test';
import { center, download, EXACT, golden, library, menu, paper, pdfPages, print, ranked, SETTINGS, sheet, start, tab } from './reports';

test.use(SETTINGS);

const VERSION = (JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')) as { version: string }).version;
const NOTE = '破同分：Buchholz Cut 1、Buchholz、直接对局；未赛对局按 FIDE C.07 第 16.4.1 条处理';
const tieBreaks = (t: Parameters<Parameters<typeof ranked>[0] & {}>[0]) => {
  Object.assign(t, { tieBreaks: [{ code: 'BH', modifier: 'C1' }, { code: 'BH', modifier: 'NONE' }, { code: 'DE', modifier: 'NONE' }] });
  t.info.arbiter = '陈裁判';
};
const layout = (more: object) => ({ 'print.layout.standings': JSON.stringify(more) });

/** The ranking sent to the print window, laid out as on paper. */
async function ranking(page: Page) {
  await tab(page, '排名');
  await menu(page, '排名表');
  await print(page);
  await paper(page);
  await page.emulateMedia({ media: 'print' });
}
/** The PDF the browser makes of it. That ends the printing, so the pages are gone after. */
const pdfOf = (page: Page) => page.pdf({ preferCSSPageSize: true, printBackground: true });
/** What each printed page shows, as laid out. */
const sections = (page: Page) => page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('section'), (s) => {
  const rows = Array.from(s.querySelectorAll('tbody tr'));
  const box = s.getBoundingClientRect();
  return {
    first: s.querySelector('header h1, header .name')?.textContent ?? '',
    headings: Array.from(s.querySelectorAll('thead'), (h) => h.textContent).join('|'),
    rows: rows.length,
    lastIsRow: (rows.at(-1)?.children.length ?? 0) > 1,
    inside: rows.every((r) => r.getBoundingClientRect().bottom <= box.bottom + 0.5),
    footer: Array.from(s.querySelectorAll('.meta span'), (x) => x.textContent!),
    sign: Array.from(s.querySelectorAll('.sign div'), (d) => ({ text: d.textContent!, line: d.querySelector('span')!.getBoundingClientRect().width, width: d.getBoundingClientRect().width, top: d.getBoundingClientRect().top })),
    tableEnd: s.querySelector('table')?.getBoundingClientRect().bottom ?? 0,
  };
}));
const mediaBox = (pdf: Buffer) => /\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)\s*\]/.exec(pdf.toString('latin1'))!.slice(1).map(Number);

/** How many pictures the PDF holds, and for each page whether it writes text. */
function inspect(pdf: Buffer) {
  const raw = pdf.toString('latin1');
  const objects = new Map(Array.from(raw.matchAll(/(?:^|\n)(\d+) 0 obj\b([\s\S]*?)endobj/g), (m) => [Number(m[1]), m[2]]));
  const content = (id: number) => {
    const body = objects.get(id)!;
    const stream = /stream\r?\n([\s\S]*?)\r?\nendstream/.exec(body)![1];
    return /FlateDecode/.test(body) ? inflateSync(Buffer.from(stream, 'latin1')).toString('latin1') : stream;
  };
  const text = [...objects.values()].filter((o) => /\/Type\s*\/Page(?!s)/.test(o)).map((o) => {
    const ids = /\/Contents\s*(\[[^\]]*\]|\d+ 0 R)/.exec(o)![1];
    return Array.from(ids.matchAll(/(\d+) 0 R/g), (m) => content(Number(m[1]))).some((c) => /\bT[jJ]\b/.test(c));
  });
  return { images: (raw.match(/\/Subtype\s*\/Image/g) ?? []).length, text };
}

test('S13-N02 the ranking ends with the tie-break line in the PDF, CSV and Excel', async ({ page }) => {
  await start(page, await ranked(tieBreaks));
  await tab(page, '排名');
  await menu(page, '排名表');
  for (const output of ['CSV', 'Excel']) {
    await center(page).getByLabel(output, { exact: true }).check();
    const file = await download(page, () => center(page).getByRole('button', { name: '保存' }).click());
    const written = readFileSync(file.path, 'utf8');
    if (output === 'CSV') expect(written.trimEnd().split('\r\n').at(-1)).toBe(NOTE);
    // The workbook is stored without compression: its last text is the line.
    else expect([...written.split('xl/worksheets/sheet2.xml<?xml')[1].split('</sheetData>')[0].matchAll(/<t xml:space="preserve">([^<]*)<\/t>/g)].at(-1)![1]).toBe(NOTE);
  }
  await center(page).getByLabel('打印机', { exact: true }).check();
  await print(page);
  const last = (await paper(page)).at(-1)!;
  expect(last.text).toContain(NOTE);
  if (golden) {
    await page.emulateMedia({ media: 'print' });
    await expect(page).toHaveScreenshot('ranking-tie-breaks.png', { fullPage: true, ...EXACT });
  }
});

test('S13-T-C-159 S13-N01 a print template goes out, comes back and prints the same to the pixel', async ({ page }, info) => {
  await start(page, await ranked());
  await tab(page, '排名');
  await menu(page, '模板库');
  await expect(library(page).getByRole('button', { name: '移除' })).toBeDisabled();
  await library(page).getByRole('button', { name: '复制' }).click();
  await library(page).getByLabel('页眉附加文字').fill('{city} {date}');
  await library(page).getByLabel('字号', { exact: true }).fill('12');
  await library(page).getByLabel('名称').fill('俱乐部版');
  await library(page).getByLabel('名称').blur();
  const out = await download(page, () => library(page).getByRole('button', { name: '导出（JSON）' }).click());
  const json = JSON.parse(readFileSync(out.path, 'utf8'));
  expect(json).toMatchObject({ format: 'open-pairing.print', name: '俱乐部版', layout: { size: 12, headerText: '{city} {date}' } });
  const map = async () => {
    await library(page).getByRole('button', { name: '报表对应' }).click();
    await library(page).getByLabel('排名表').selectOption('俱乐部版');
    await library(page).getByRole('button', { name: '关闭' }).click();
  };
  const printedRanking = async () => {
    await page.evaluate(() => { (window as unknown as { printed: number }).printed = 0; window.dispatchEvent(new Event('afterprint')); });
    await menu(page, '排名表');
    await print(page);
    const [first] = await paper(page);
    expect(first.text).toContain('2026-05-02');
    await page.emulateMedia({ media: 'print' });
    const picture = await page.screenshot({ fullPage: true });
    await page.emulateMedia({ media: 'screen' });
    return picture;
  };
  await map();
  const before = await printedRanking();
  await menu(page, '模板库');
  await library(page).getByRole('listbox').getByRole('option', { name: '俱乐部版' }).click();
  await library(page).getByRole('button', { name: '移除' }).click();
  await expect(library(page).getByRole('listbox').getByRole('option')).toHaveCount(1);
  await library(page).locator('input[accept*="json"]').setInputFiles({ name: 'club.print.json', mimeType: 'application/json', buffer: readFileSync(out.path) });
  await expect(library(page).getByRole('listbox').getByRole('option')).toHaveCount(2);
  await map();
  expect((await printedRanking()).equals(before), 'the same pixels before export and after import').toBe(true);

  // A batch: one PDF, as many pages as each list alone, in the order checked.
  const batch = async (lists: string[]) => {
    await page.evaluate(() => { (window as unknown as { printed: number }).printed = 0; window.dispatchEvent(new Event('afterprint')); });
    await menu(page, '模板库');
    await library(page).getByRole('button', { name: '批量打印' }).click();
    for (const list of lists) await library(page).locator('.batch').getByLabel(list, { exact: true }).check();
    await library(page).locator('.batch').getByRole('button', { name: '批量打印' }).click();
    const pages = await paper(page);
    await page.emulateMedia({ media: 'print' });
    const pdf = await page.pdf({ path: info.outputPath('batch.pdf'), preferCSSPageSize: true });
    await page.emulateMedia({ media: 'screen' });
    return { lists: [...new Set(pages.map((p) => p.list))], pages: pdfPages(pdf) };
  };
  const alone = [await batch(['排名表']), await batch(['交叉表']), await batch(['对阵表（按台号）'])];
  const together = await batch(['排名表', '交叉表', '对阵表（按台号）']);
  expect(together.lists).toEqual(['standings', 'crossTable', 'pairings']);
  expect(together.pages).toBe(alone.reduce((n, one) => n + one.pages, 0));
});

test('S13-E01 a template column this event does not have is named and left out', async ({ page }) => {
  await start(page, await ranked());
  await tab(page, '排名');
  await menu(page, '模板库');
  const template = (name: string, standings: string[]) => ({ name: `${name}.json`, mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ format: 'open-pairing.print', version: 1, name, layout: {}, columns: { standings } })) });
  const file = library(page).locator('input[accept*="json"]');
  await file.setInputFiles(template('无称号列', ['rank', 'name', 'points']));
  await file.setInputFiles(template('有称号列', ['rank', 'name', 'nationalTitle', 'points']));
  await expect(library(page).getByText('模板里的‘本国称号’列本赛事没有，已略过。')).toBeVisible();
  const table = async (name: string) => {
    await menu(page, '模板库');
    await library(page).getByRole('button', { name: '报表对应' }).click();
    await library(page).getByLabel('排名表').selectOption(name);
    await library(page).getByRole('button', { name: '关闭' }).click();
    await menu(page, '排名表');
    await expect(sheet(page).locator('th')).toHaveText(['名次', '名称', '积分']);
    const html = await sheet(page).locator('section').first().innerHTML();
    await center(page).getByRole('button', { name: '取消' }).click();
    return html;
  };
  await library(page).getByRole('button', { name: '关闭' }).click();
  const without = await table('无称号列');
  const left = await table('有称号列');
  expect(left).toBe(without);
  if (golden) {
    await menu(page, '排名表');
    await expect(sheet(page).locator('section').first()).toHaveScreenshot('column-left-out.png', EXACT);
  }
});

for (const [locale, box] of [['zh-CN', [595.28, 841.89]], ['en-US', [612, 792]], ['es-MX', [612, 792]], ['en-PH', [612, 792]]] as const) {
  test.describe(locale, () => {
    test.use({ locale });
    test(`S13-N10 the paper of a ${locale} machine is ${box.join('×')} points`, async ({ page }) => {
      await start(page, await ranked());
      await ranking(page);
      const [width, height] = mediaBox(await pdfOf(page));
      expect(Math.abs(width - box[0])).toBeLessThanOrEqual(0.5);
      expect(Math.abs(height - box[1])).toBeLessThanOrEqual(0.5);
    });
  });
}

test('S13-N16 S13-N17 every page repeats the event and the headings, and no row or title is cut off', async ({ page }) => {
  const made = await ranked();
  await start(page, made, layout({ rowsPerPage: 13 }));
  await ranking(page);
  const pages = await sections(page);
  // 40 players: 13, 13, 11 and the one left over takes two along.
  expect(pages.length).toBeGreaterThan(2);
  const [first] = pages;
  for (const one of pages) {
    expect(one.first).toBe((await made.saved() as { name: string }[])[0].name);
    expect(one.headings).toBe(first.headings);
    expect(one.rows).toBeGreaterThanOrEqual(3);
    expect(one.lastIsRow).toBe(true);
    expect(one.inside).toBe(true);
  }
});

test('S13-N19 S13-N20 the footer says what made the paper and when; the signatures close the last page', async ({ page }) => {
  await start(page, await ranked(tieBreaks), layout({ rowsPerPage: 15 }));
  await ranking(page);
  const pages = await sections(page);
  expect(pages.length).toBe(3);
  pages.forEach((one, i) => {
    expect(one.footer).toEqual([`Ason Chess Manager ${VERSION} · 生成于 2026-05-02 18:00 UTC+4`, '陈裁判', `第 ${i + 1} 页 / 共 3 页`]);
  });
  expect(pages.slice(0, -1).flatMap((p) => p.sign)).toEqual([]);
  const { sign, tableEnd } = pages.at(-1)!;
  expect(sign.map((s) => s.text)).toEqual(['总裁判', '主办方', '日期']);
  for (const one of sign) {
    expect(one.width).toBeCloseTo(sign[0].width, 0);
    // 45 mm on an upright A4 page.
    expect(one.line).toBeCloseTo(45 * 96 / 25.4, 0);
    expect(one.top).toBeGreaterThan(tableEnd);
  }
});

test('S13-E11 without an arbiter the middle of the footer is empty, and there are still three signatures', async ({ page }) => {
  await start(page, await ranked());
  await ranking(page);
  const last = (await sections(page)).at(-1)!;
  expect(last.footer[1]).toBe('');
  expect(last.sign).toHaveLength(3);
});

test('S13-E12 without logos the two ends of the header are blank paper', async ({ page }) => {
  await start(page, await ranked());
  await ranking(page);
  const header = page.locator('#print-host header').first();
  await expect(header.locator('img')).toHaveCount(0);
  const box = (await header.boundingBox())!;
  for (const x of [box.x, box.x + box.width - 113]) {
    const shot = await page.screenshot({ clip: { x, y: box.y, width: 113, height: box.height - 2 } });
    const dark = await page.evaluate(async (source) => {
      const image = new Image();
      image.src = source;
      await image.decode();
      const canvas = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height });
      const context = canvas.getContext('2d')!;
      context.drawImage(image, 0, 0);
      return context.getImageData(0, 0, image.width, image.height).data.filter((v) => v !== 255).length;
    }, `data:image/png;base64,${shot.toString('base64')}`);
    expect(dark).toBe(0);
  }
});

/** A grey PNG of this size, drawn by the browser. */
const png = (page: Page, width: number, height: number) => page.evaluate(([w, h]) => {
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const context = canvas.getContext('2d')!;
  context.fillStyle = '#888';
  context.fillRect(0, 0, w, h);
  return canvas.toDataURL('image/png');
}, [width, height] as const);
const SVG = `data:image/svg+xml;base64,${Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="4"/></svg>').toString('base64')}`;
const WARNING = '徽标分辨率低于 300 dpi，打印可能不清晰。请换用 SVG 或更大的图片。';

test('S13-B13 a bitmap logo under 300 dpi at 12 mm is warned about, a sharp one and an SVG are not', async ({ page }) => {
  await start(page, await ranked());
  await tab(page, '排名');
  // 141 pixels on 12 mm is 299 dpi; 142 is over 300.
  for (const [logo, warned] of [[await png(page, 141, 141), true], [await png(page, 142, 142), false], [SVG, false]] as const) {
    await page.evaluate((value) => localStorage.setItem('print.layout.standings', value), JSON.stringify({ logoLeft: logo }));
    await menu(page, '排名表');
    await expect(sheet(page).locator('header img')).toHaveCount(1);
    await expect(center(page).getByText(WARNING)).toHaveCount(warned ? 1 : 0);
    await center(page).getByRole('button', { name: '取消' }).click();
  }
  // The SVG stays a drawing in the PDF.
  await ranking(page);
  expect(inspect(await pdfOf(page)).images).toBe(0);
});

const FOUR = [['排名', '排名表'], ['排名', '交叉表'], ['对阵', '对阵表（按台号）'], ['对阵', '成绩表']] as const;
/** Each of four reports as a PDF. */
async function four(page: Page, spoil?: () => Promise<void>) {
  const out = [];
  for (const [view, item] of FOUR) {
    await page.emulateMedia({ media: 'screen' });
    await page.evaluate(() => { (window as unknown as { printed: number }).printed = 0; window.dispatchEvent(new Event('afterprint')); });
    await tab(page, view);
    await menu(page, item);
    await print(page);
    await paper(page);
    await spoil?.();
    await page.emulateMedia({ media: 'print' });
    out.push(inspect(await page.pdf({ preferCSSPageSize: true, printBackground: true })));
  }
  return out;
}
const isText = (report: ReturnType<typeof inspect>) => report.images === 0 && report.text.length > 0 && report.text.every(Boolean);

test('S13-N30 four reports are text all through, with no picture of anything', async ({ page }) => {
  await start(page, await ranked());
  for (const report of await four(page)) expect(isText(report), JSON.stringify(report)).toBe(true);
});

test('S13-E13 the check of S13-N30 fails for a table drawn as a picture', async ({ page }) => {
  await start(page, await ranked());
  const picture = await png(page, 400, 200);
  const reports = await four(page, () => page.evaluate((source) => new Promise<void>((done) => {
    for (const table of document.getElementById('print-host')!.shadowRoot!.querySelectorAll('table')) {
      const image = new Image();
      image.onload = () => done();
      image.src = source;
      table.replaceWith(image);
    }
  }), picture));
  for (const report of reports) expect(isText(report)).toBe(false);
});
