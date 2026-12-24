// S13: the layout standard (F1–F12), measured on the pages as laid out for
// paper and on the PDF the browser makes of them. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { at, fx, json } from './fx';
import { pdfText } from './pdf-text';
import { center, download, library, listed, menu, paper, print, printed, ranked, SETTINGS, sheet, start, tab } from './reports';

test.use(SETTINGS);

const PX_PER_MM = 96 / 25.4;
/** The dialog on one list of the ranking tab. */
const ask = async (page: Page, item = '排名表') => {
  await tab(page, '排名');
  await menu(page, item);
};
const toPaper = async (page: Page) => {
  await print(page);
  await paper(page);
  await page.emulateMedia({ media: 'print' });
};
const pdfOf = (page: Page) => page.pdf({ preferCSSPageSize: true, printBackground: true });
const mediaBox = (pdf: Buffer) => /\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)\s*\]/.exec(pdf.toString('latin1'))!.slice(1).map(Number);

/** Each printed page: its paddings and where its text and lines are, from its own edges. */
const boxes = (page: Page) => page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('section'), (s) => {
  const own = s.getBoundingClientRect();
  const rects: DOMRect[] = [];
  const walk = document.createTreeWalker(s, NodeFilter.SHOW_TEXT);
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    if (!node.textContent!.trim()) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    rects.push(...range.getClientRects());
  }
  rects.push(...Array.from(s.querySelectorAll('table, header, .sign span'), (e) => e.getBoundingClientRect()));
  return {
    list: s.dataset.list!,
    width: own.width, height: own.height,
    left: Math.min(...rects.map((r) => r.left - own.left)), right: Math.max(...rects.map((r) => r.right - own.left)),
    top: Math.min(...rects.map((r) => r.top - own.top)), bottom: Math.max(...rects.map((r) => r.bottom - own.top)),
    padding: [getComputedStyle(s).paddingLeft, getComputedStyle(s).paddingRight].map(parseFloat),
    meta: Array.from(s.querySelectorAll('.meta span'), (x) => x.textContent!),
  };
}));

test('S13-N11 all text and lines keep 15 mm from the edges, 20 mm from a bound one', async ({ page }) => {
  await start(page, await ranked());
  for (const binding of [false, true]) {
    await ask(page);
    await center(page).getByLabel('装订留边').setChecked(binding);
    await toPaper(page);
    for (const p of await boxes(page)) {
      expect(p.left).toBeGreaterThanOrEqual((binding ? 20 : 15) * PX_PER_MM - 0.5);
      expect(p.right).toBeLessThanOrEqual(p.width - 15 * PX_PER_MM + 0.5);
      expect(p.top).toBeGreaterThanOrEqual(15 * PX_PER_MM - 0.5);
      expect(p.bottom).toBeLessThanOrEqual(p.height - 15 * PX_PER_MM + 0.5);
    }
    await page.evaluate(() => window.dispatchEvent(new Event('afterprint')));
    await page.emulateMedia({ media: 'screen' });
  }
});

test('S13-N15 columns line up: names on the left, numbers on the right, points on the point', async ({ page }) => {
  await start(page, await ranked());
  await ask(page);
  await toPaper(page);
  const columns = await page.evaluate(() => {
    const root = document.getElementById('print-host')!.shadowRoot!;
    const keys = Array.from(root.querySelector('thead tr')!.children, (th) => (th as HTMLElement).dataset.key!);
    return keys.map((key, i) => {
      const cells = Array.from(root.querySelectorAll('tbody tr:not(.group)'), (row) => row.children[i]).filter((td) => td.textContent);
      return {
        key,
        cells: cells.map((td) => {
          const node = td.firstChild!;
          const range = document.createRange();
          range.selectNodeContents(node);
          const box = range.getBoundingClientRect();
          const at = td.textContent!.indexOf('.');
          let point = null;
          if (at >= 0) {
            range.setStart(node, at);
            range.setEnd(node, at + 1);
            point = range.getBoundingClientRect().left;
          }
          return { text: td.textContent!, left: box.left, right: box.right, point };
        }),
      };
    });
  });
  const spread = (values: number[]) => Math.max(...values) - Math.min(...values);
  // Half a point.
  const near = 2 / 3;
  const of = (key: string) => columns.find((c) => c.key === key)!.cells;
  expect(spread(of('name').map((c) => c.left))).toBeLessThanOrEqual(near);
  for (const key of ['rank', 'number', 'rating']) expect(spread(of(key).map((c) => c.right)), key).toBeLessThanOrEqual(near);
  const scores = columns.filter((c) => c.key === 'points' || c.key.startsWith('tie'));
  expect(scores.length).toBeGreaterThan(1);
  for (const column of scores) {
    const decimals = column.cells.map((c) => c.text.split('.')[1]?.length ?? 0);
    expect(new Set(decimals).size, column.key).toBe(1);
    expect(spread(column.cells.map((c) => c.right)), column.key).toBeLessThanOrEqual(near);
    if (decimals[0]) expect(spread(column.cells.map((c) => c.point!)), column.key).toBeLessThanOrEqual(near);
  }
});

/** The colours text and lines are drawn in, and the contrast of each text with white. */
const inks = (page: Page) => page.evaluate(() => {
  const root = document.getElementById('print-host')!.shadowRoot!;
  const rgb = (c: string) => c.match(/[\d.]+/g)!.map(Number);
  const light = ([r, g, b]: number[]) => [r, g, b].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4))
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const grey: boolean[] = [];
  const contrast: number[] = [];
  for (const e of root.querySelectorAll('section, section *')) {
    const style = getComputedStyle(e);
    const colours = [style.color, ...(['Top', 'Bottom'] as const).filter((side) => parseFloat(style[`border${side}Width`]) > 0).map((side) => style[`border${side}Color`])];
    for (const colour of colours) grey.push(new Set(rgb(colour).slice(0, 3)).size === 1);
    if (Array.from(e.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent!.trim())) contrast.push(1.05 / (light(rgb(style.color)) + 0.05));
  }
  return { grey, contrast, images: Array.from(root.querySelectorAll('img'), (i) => getComputedStyle(i).filter) };
});
/** A red square, as a logo. */
const RED = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==';

test('S13-N24 S13-N31 everything is black or grey and reads at 7:1; colour is the logo alone', async ({ page }) => {
  await start(page, await ranked(), { 'print.layout.standings': JSON.stringify({ logoLeft: RED }) });
  for (const colour of [false, true]) {
    await ask(page);
    await center(page).getByLabel('徽标用彩色').setChecked(colour);
    await toPaper(page);
    const found = await inks(page);
    expect(found.grey.every(Boolean)).toBe(true);
    expect(Math.min(...found.contrast)).toBeGreaterThanOrEqual(7);
    expect(found.images.length).toBeGreaterThan(0);
    expect(found.images.every((filter) => filter === (colour ? 'none' : 'grayscale(1)'))).toBe(true);
    await page.evaluate(() => window.dispatchEvent(new Event('afterprint')));
    await page.emulateMedia({ media: 'screen' });
  }
});

test('S13-N32 no line is a hairline', async ({ page }) => {
  await start(page, await ranked());
  await ask(page);
  await toPaper(page);
  const widths = await page.evaluate(() => {
    const root = document.getElementById('print-host')!.shadowRoot!;
    return Array.from(root.querySelectorAll('style'), (s) => s.textContent!).join('')
      .match(/border[\w-]*:\s*[\d.]+(pt|px|mm)/g)!.map((rule) => rule.split(':')[1].trim());
  });
  expect(widths.length).toBeGreaterThan(3);
  for (const width of widths) {
    const points = parseFloat(width) * (width.endsWith('mm') ? 72 / 25.4 : width.endsWith('px') ? 0.75 : 1);
    expect(points, width).toBeGreaterThanOrEqual(0.25);
  }
  const pdf = (await pdfOf(page)).toString('latin1');
  expect(pdf).not.toMatch(/(^|\s)0 w\s/);
});

test('S13-N33 A4 and Letter are each laid out, neither is the other scaled', async ({ page }) => {
  await start(page, await ranked());
  for (const [name, width, height] of [['A4', 595.28, 841.89], ['Letter', 612, 792]] as const) {
    await ask(page);
    await center(page).getByLabel('纸张').selectOption(name);
    await toPaper(page);
    const size = await page.evaluate(() => getComputedStyle(document.getElementById('print-host')!.shadowRoot!.querySelector('td')!).fontSize);
    expect(parseFloat(size)).toBeCloseTo(8.5 * 96 / 72, 2);
    const box = mediaBox(await pdfOf(page));
    expect(Math.abs(box[0] - width)).toBeLessThan(1);
    expect(Math.abs(box[1] - height)).toBeLessThan(1);
    await page.emulateMedia({ media: 'screen' });
  }
});

test('S13-N34 on both sides the wide edge is inside, the page number outside, each report on a new leaf', async ({ page }) => {
  await start(page, await ranked(), { 'print.pack.pairings': JSON.stringify(['pairings', 'alphaPairings']) });
  await menu(page, '打印本轮全套');
  await center(page).getByLabel('双面打印').check();
  await toPaper(page);
  const pages = await boxes(page);
  expect(pages.length).toBeGreaterThanOrEqual(3);
  for (const [i, p] of pages.entries()) {
    const odd = i % 2 === 0;
    expect(p.padding[0]).toBeCloseTo((odd ? 20 : 15) * PX_PER_MM, 0);
    expect(p.padding[1]).toBeCloseTo((odd ? 15 : 20) * PX_PER_MM, 0);
    const number = odd ? p.meta.at(-1)! : p.meta[0];
    // The blank back of a leaf has its head and foot but no number of its own.
    if (number) expect(number).toMatch(/第 \d+ 页/);
  }
  const second = pages.findIndex((p) => p.list === 'alphaPairings');
  expect(second % 2).toBe(0);
});

test('S13-N36 the wall poster of round 6', async ({ page }) => {
  await start(page, await fx(at(5), { next: true }));
  await tab(page, '对阵');
  await menu(page, '对阵表（按台号）');
  await center(page).getByLabel('张贴版（大字）').check();
  await toPaper(page);
  const found = await page.evaluate(() => {
    const root = document.getElementById('print-host')!.shadowRoot!;
    const size = (selector: string) => Math.round(parseFloat(getComputedStyle(root.querySelector(selector)!).fontSize) * 0.75 * 10) / 10;
    return Array.from(root.querySelectorAll('section'), (s) => ({
      orientation: s.dataset.orientation,
      body: size('td'), head: size('th'), title: size('.title'),
      columns: Array.from(s.querySelectorAll('th'), (th) => th.dataset.key),
      corner: s.firstElementChild!.textContent,
    }));
  });
  expect(found.length).toBeGreaterThan(0);
  for (const p of found) {
    expect(p).toEqual({ orientation: 'portrait', body: 14, head: 14, title: 24, columns: ['board', 'white', 'black', 'result'], corner: '第 6 轮' });
  }
});

test('S13-B10 a name of 60 characters takes two lines, whole and inside its cell', async ({ page }) => {
  const long = 'Maximiliano Bartholomew Wolfeschlegelstein-Fitzgerald Junior';
  expect(long).toHaveLength(60);
  await start(page, await ranked((t) => { t.players[0].name = long; }));
  await ask(page);
  await toPaper(page);
  const cell = await page.evaluate((name) => {
    const root = document.getElementById('print-host')!.shadowRoot!;
    const span = Array.from(root.querySelectorAll<HTMLElement>('td .wrap')).find((s) => s.textContent === name)!;
    const td = span.closest('td')!;
    const range = document.createRange();
    range.selectNodeContents(span);
    const lines = new Set(Array.from(range.getClientRects(), (r) => Math.round(r.top))).size;
    const [inner, outer] = [span.getBoundingClientRect(), td.getBoundingClientRect()];
    return { lines, inside: inner.left >= outer.left && inner.right <= outer.right && inner.top >= outer.top - 0.5 && inner.bottom <= outer.bottom + 0.5,
      size: parseFloat(getComputedStyle(span).fontSize) * 0.75 };
  }, long);
  expect(cell).toMatchObject({ lines: 2, inside: true });
  expect(cell.size).toBeGreaterThanOrEqual(7);
  const text = pdfText(await pdfOf(page)).join('').replace(/\s+/g, '');
  expect(text).toContain(long.replace(/\s+/g, ''));
});

test('S13-N22 the 40 Chinese names are text in the PDF, in the order of the ranking', async ({ page }) => {
  const made = await fx('FX-08', { next: true });
  await start(page, made);
  await ask(page);
  await toPaper(page);
  const ranking = await page.evaluate(() => {
    const root = document.getElementById('print-host')!.shadowRoot!;
    const at = Array.from(root.querySelector('thead tr')!.children).findIndex((th) => (th as HTMLElement).dataset.key === 'name');
    return Array.from(root.querySelectorAll('tbody tr'), (row) => row.children[at].textContent!);
  });
  expect([...ranking].sort()).toEqual((json('FX-08') as Tournament).players.map((p) => p.name).sort());
  // F7: the print window offers the event, the list and the round as the file name.
  await expect(page).toHaveTitle('FX-08_排名表_第 1 轮');
  const text = pdfText(await pdfOf(page)).join('');
  let from = 0;
  for (const name of ranking) {
    const found = text.indexOf(name, from);
    expect(found, `${name} is missing or out of order`).toBeGreaterThanOrEqual(0);
    from = found + name.length;
  }
});

test('S13-N29 the CSV for programs names its columns as the published JSON does', async ({ page }) => {
  await start(page, await ranked());
  await ask(page);
  await center(page).getByLabel('CSV', { exact: true }).check();
  await center(page).getByLabel('机器可读表头').check();
  const file = await download(page, () => center(page).getByRole('button', { name: '保存' }).click());
  const lines = readFileSync(file.path, 'utf8').replace('\ufeff', '').trimEnd().split('\r\n');
  const head = lines[0].split(',');
  expect(head).toEqual(expect.arrayContaining(['rank', 'startNo', 'name', 'points', 'tb1']));
  for (const name of head) expect(name).toMatch(/^(rank|startNo|name|title|ratingFide|fed|club|fideId|birthYear|sex|ratingNational|nationalId|points|tb\d+|latinName|group)$/);
  // Nothing after the players: a program reads rows only.
  expect(lines).toHaveLength(41);
});

test('S13-E10 a name no font has letters for makes no PDF and says whose it is', async ({ page }) => {
  await start(page, await ranked((t) => { t.players[0].name = '张\ue000'; }));
  await ask(page);
  await expect(center(page).getByRole('alert')).toHaveText(/^姓名“张\ue000”含有内置字体无法显示的字符，PDF 不能生成。请修改姓名或补拉丁名。（第 \d+ 行）$/);
  await expect(center(page).getByRole('button', { name: '打印', exact: true })).toBeDisabled();
  await center(page).getByLabel('PDF', { exact: true }).check();
  await expect(center(page).getByRole('button', { name: '打印', exact: true })).toBeDisabled();
  expect(await printed(page)).toBe(0);
});

test('S13-B01 a change of paper or columns is in the preview within 300 ms', async ({ page }) => {
  await start(page, await ranked());
  await ask(page);
  await expect(sheet(page).locator('section').first()).toBeVisible();
  const frame = center(page).locator('iframe');
  const timed = async (change: () => Promise<unknown>) => {
    const before = await frame.getAttribute('srcdoc');
    const from = Date.now();
    await change();
    await expect.poll(() => frame.getAttribute('srcdoc'), { intervals: [5] }).not.toBe(before);
    return Date.now() - from;
  };
  expect(await timed(() => center(page).getByLabel('纸张').selectOption('A3'))).toBeLessThanOrEqual(300);
  await center(page).getByRole('button', { name: /列/ }).click();
  expect(await timed(() => center(page).getByLabel('等级分', { exact: true }).uncheck())).toBeLessThanOrEqual(300);
});

for (const event of ['FX-02@R5', 'FX-08'] as const) {
  test(`S13-N11 every list of ${event} in one batch keeps within the margins`, async ({ page }) => {
    await start(page, await listed(event));
    await page.getByRole('button', { name: '打印 ▾' }).click();
    await page.getByRole('menuitem', { name: '模板库', exact: true }).click();
    await library(page).getByRole('button', { name: '批量打印' }).first().click();
    for (const box of await library(page).locator('fieldset').first().getByRole('checkbox').all()) await box.check();
    await library(page).getByRole('button', { name: '批量打印', exact: true }).last().click();
    await paper(page);
    await page.emulateMedia({ media: 'print' });
    const pages = await boxes(page);
    expect(new Set(pages.map((p) => p.list)).size).toBe(24);
    // Cards are cut apart, so they have their own edges.
    const cards = ['scoresheets', 'tableTents', 'gameCards', 'resultSlips', 'certificates'];
    const outside = pages.filter((p) => !cards.includes(p.list)).filter((p) => p.left < 15 * PX_PER_MM - 0.5 || p.top < 15 * PX_PER_MM - 0.5
      || p.right > p.width - 15 * PX_PER_MM + 0.5 || p.bottom > p.height - 15 * PX_PER_MM + 0.5)
      .map((p) => `${p.list} ${[p.left, p.top, p.width - p.right, p.height - p.bottom].map(Math.round)}`);
    expect(outside).toEqual([]);
    // No table runs into the foot of its page.
    const crowded = await page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('section'), (s) => {
      const end = s.querySelector(':scope > .columns')?.getBoundingClientRect().bottom ?? 0;
      return end > (s.querySelector(':scope > footer')?.getBoundingClientRect().top ?? Infinity) + 0.5 ? s.dataset.list : '';
    }).filter(Boolean));
    expect(crowded).toEqual([]);
  });
}
