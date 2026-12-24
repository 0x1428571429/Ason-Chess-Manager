import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { event, open } from './event';

// S13: printing and export. Invented players only.
const NAMES = ['张明远', '王小雨', '李思琪', '陈浩然', 'Bela Torok', 'Carmen Ruiz', 'Elif Demir', 'Hugo Lind', 'Ivana Novak', 'Jonas Weber', 'Kaito Mori', 'Lina Haddad'];
/** Goldens were drawn on macOS; fonts differ elsewhere. */
const golden = process.platform === 'darwin';

async function harbour(rounds = 3, names = NAMES) {
  const made = await event(rounds, names.length);
  const saved = made.saved() as { players: Record<string, unknown>[] }[];
  saved[0].players.forEach((player, i) => Object.assign(player, {
    name: names[i], federation: ['CHN', 'HUN', 'ESP'][i % 3], club: ['Harbour', 'Lighthouse'][i % 2], sex: i % 3 ? 'm' : 'f',
  }));
  // A prize, so that the prize lists have something to say.
  Object.assign(saved[0], { prizeTable: { prizes: [{ id: 1, category: 'overall', place: 1, amount: 100 }] } });
  Object.assign(saved[0], { tieBreaks: ['BH', 'SB', 'WIN', 'BPG', 'PS'].map((code) => ({ code, modifier: 'NONE' })) });
  return { ...made, saved: () => saved as object[] };
}

/** Opens the app with a fixed clock and a print window that only takes note. */
async function start(page: Page, made: Awaited<ReturnType<typeof harbour>>, stored: Record<string, string> = {}) {
  await page.clock.setFixedTime(new Date('2026-05-02T18:00:00'));
  await page.addInitScript(() => { (window as unknown as { printed: number }).printed = 0; window.print = () => { (window as unknown as { printed: number }).printed++; }; });
  await open(page, made, stored);
}

const center = (page: Page) => page.getByRole('dialog', { name: '打印与导出' });
const library = (page: Page) => page.getByRole('dialog', { name: '模板库' });
const sheet = (page: Page) => center(page).frameLocator('iframe');
const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
async function menu(page: Page, item: string) {
  await page.getByRole('button', { name: '打印 ▾' }).click();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
}
const print = (page: Page) => center(page).getByRole('button', { name: '打印', exact: true }).click();
const printed = (page: Page) => page.evaluate(() => (window as unknown as { printed: number }).printed);
/** What went to the system's print window: each page's list and its text. */
async function paper(page: Page) {
  await expect.poll(() => printed(page)).toBeGreaterThan(0);
  return page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('section'),
    (s) => ({ list: s.dataset.list!, orientation: s.dataset.orientation!, text: s.textContent! })));
}
const pdfPages = (pdf: Buffer) => pdf.toString('latin1').match(/\/Type\s*\/Page(?!s)/g)!.length;
async function download(page: Page, click: () => Promise<void>) {
  const [file] = await Promise.all([page.waitForEvent('download'), click()]);
  return { name: file.suggestedFilename(), path: await file.path() };
}

test('T01 every list opens from the menu of lists, with its preview', async ({ page }) => {
  await start(page, await harbour());
  await page.getByRole('button', { name: '列表', exact: true }).click();
  const lists = center(page).getByLabel('列表', { exact: true });
  const values = await lists.locator('option').evaluateAll((all) => all.map((o) => (o as HTMLOptionElement).value));
  expect(values).toHaveLength(21);
  for (const value of values) {
    await lists.selectOption(value);
    await expect(sheet(page).locator(`section[data-list="${value}"]`).last()).toBeVisible();
    await expect(sheet(page).locator('p.empty')).toHaveCount(0);
  }
  for (const [output, extension] of [['HTML', 'html'], ['Excel', 'xlsx'], ['文本', 'txt'], ['CSV', 'csv']]) {
    await center(page).getByLabel(output, { exact: true }).check();
    const file = await download(page, () => center(page).getByRole('button', { name: '保存' }).click());
    expect(file.name).toMatch(new RegExp(`\\.${extension}$`));
    expect(readFileSync(file.path).length).toBeGreaterThan(100);
  }
});

test('the print button of each tab offers that tab’s lists, the newer reports in their order', async ({ page }) => {
  await start(page, await harbour());
  const items = async () => {
    await page.getByRole('button', { name: '打印 ▾' }).click();
    const names = await page.getByRole('menuitem').allTextContents();
    await page.getByRole('button', { name: '打印 ▾' }).click();
    return names;
  };
  expect(await items()).toEqual(['对阵表（按台号）', '对阵表（按姓名）', '成绩表', '记录纸', '台签', '成绩条', '对阵检查表', '对局卡', '打印本轮全套', '模板库']);
  await tab(page, '排名');
  expect((await items()).slice(0, 3)).toEqual(['排名表', '成绩表', '交叉表']);
  await tab(page, '棋手');
  expect((await items())[0]).toBe('起始名单');
});

test('Ctrl+P opens the list of the view on screen, and the keys walk the window in order', async ({ page }) => {
  await start(page, await harbour());
  await page.keyboard.press('ControlOrMeta+p');
  const list = center(page).getByLabel('列表', { exact: true });
  await expect(list).toHaveValue('pairings');
  await expect(list).toBeFocused();
  const focused = () => page.evaluate(() => {
    const at = document.activeElement as HTMLInputElement;
    return at.closest('label')?.firstChild?.textContent?.trim() || at.closest('label')?.textContent?.trim() || at.textContent?.trim();
  });
  const walk: (string | undefined)[] = [];
  for (let i = 0; i < 9; i++) {
    await page.keyboard.press('Tab');
    walk.push(await focused());
  }
  expect(walk).toEqual(['轮次', '打印机', '纸张', '字号', '列：选择…', '页眉（赛事名、日期、标志）', '页脚（裁判长签名栏、页码）', '份数', '取消']);
  await page.keyboard.press('Escape');
  await expect(center(page)).toHaveCount(0);
  await tab(page, '排名');
  await page.keyboard.press('ControlOrMeta+p');
  await expect(list).toHaveValue('standings');
});

test('an empty round says so and cannot be printed; without a printer PDF is chosen', async ({ page }) => {
  await page.addInitScript(() => { (window as unknown as { __NO_PRINTER__: boolean }).__NO_PRINTER__ = true; });
  await start(page, await harbour(0));
  await page.keyboard.press('ControlOrMeta+p');
  await expect(center(page).getByText('第 1 轮还没有对阵')).toBeVisible();
  await expect(center(page).getByRole('button', { name: '打印', exact: true })).toBeDisabled();
  await expect(center(page).getByText('没有找到打印机')).toBeVisible();
  await expect(center(page).getByLabel('PDF', { exact: true })).toBeChecked();
  await expect(center(page).getByLabel('打印机', { exact: true })).toBeDisabled();
});

test('a category offered selects its players, and only them', async ({ page }) => {
  const made = await harbour();
  (made.saved() as { players: Record<string, unknown>[] }[])[0].players.forEach((p, i) => Object.assign(p, { birth: i < 2 ? '2016' : '2010' }));
  await start(page, made);
  await tab(page, '排名');
  await menu(page, '排名表');
  const rows = sheet(page).locator('tbody tr');
  const category = center(page).getByLabel('分类', { exact: true });
  await expect(rows).toHaveCount(12);
  await category.selectOption('sex:f');
  await expect(rows).toHaveCount(4);
  await category.selectOption('age:U10');
  await expect(rows).toHaveCount(2);
  await category.selectOption('federation:HUN');
  await expect(rows).toHaveCount(4);
});

test('S13-N01 R20 every list looks as it did', async ({ page }) => {
  test.skip(!golden, 'goldens are drawn on macOS');
  // Tall enough that a whole page of the preview is in view.
  await page.setViewportSize({ width: 1280, height: 1500 });
  await start(page, await harbour());
  await page.getByRole('button', { name: '列表', exact: true }).click();
  const lists = center(page).getByLabel('列表', { exact: true });
  for (const value of await lists.locator('option').evaluateAll((all) => all.map((o) => (o as HTMLOptionElement).value))) {
    await lists.selectOption(value);
    const first = sheet(page).locator(`section[data-list="${value}"]`);
    await expect(first).toBeVisible();
    await expect.soft(first).toHaveScreenshot(`list-${value}.png`);
  }
});

test('the print key never prints a picture of the app', async ({ page }) => {
  await start(page, await harbour());
  await page.evaluate(() => window.addEventListener('keydown', (e) => { if (e.key === 'p') setTimeout(() => { (window as unknown as { kept: boolean }).kept = e.defaultPrevented; }); }));
  for (let i = 0; i < 2; i++) {
    await page.keyboard.press('ControlOrMeta+p');
    await expect(center(page)).toBeVisible();
    await expect.poll(() => page.evaluate(() => (window as unknown as { kept: boolean }).kept)).toBe(true);
    await page.evaluate(() => { (window as unknown as { kept: boolean }).kept = false; });
  }
});

test('a list that takes long shows that it is working and can be given up', async ({ page }) => {
  await page.addInitScript(() => {
    const send = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: []) {
      if ((window as unknown as { slow: boolean }).slow) setTimeout(() => send.call(this, message, ...rest), 2500);
      else send.call(this, message, ...rest);
    } as typeof send;
  });
  await start(page, await harbour());
  await page.keyboard.press('ControlOrMeta+p');
  await expect(sheet(page).locator('section').first()).toBeVisible();
  await page.evaluate(() => { (window as unknown as { slow: boolean }).slow = true; });
  await print(page);
  await expect(center(page).getByText('正在生成…')).toBeVisible();
  await center(page).getByRole('button', { name: '取消' }).first().click();
  await expect(center(page).getByText('正在生成…')).toHaveCount(0);
  await page.waitForTimeout(2000);
  expect(await printed(page)).toBe(0);
});

test('T03 the columns chosen for a list are remembered for that list only', async ({ page }) => {
  await start(page, await harbour());
  await tab(page, '排名');
  await menu(page, '排名表');
  // The preview's frame loads again after each change, so only a waiting check is safe.
  const first = () => sheet(page).locator('th').first();
  await expect(sheet(page).locator('th').filter({ hasText: '协会' })).toHaveCount(1);
  await center(page).getByRole('button', { name: '列：选择…' }).click();
  await center(page).locator('li[data-column="federation"] input').uncheck();
  await center(page).locator('li[data-column="club"] input').check();
  await expect(sheet(page).locator('th').filter({ hasText: '俱乐部' })).toHaveCount(1);
  await center(page).locator('li[data-column="name"]').dragTo(center(page).locator('li[data-column="rank"]'));
  await expect(first()).toHaveText('名称');
  await expect(sheet(page).locator('th').filter({ hasText: '协会' })).toHaveCount(0);
  await center(page).getByRole('button', { name: '取消' }).click();
  await page.reload();
  await tab(page, '排名');
  await menu(page, '排名表');
  await expect(first()).toHaveText('名称');
  await expect(sheet(page).locator('th').filter({ hasText: '协会' })).toHaveCount(0);
  // Another list keeps its own.
  await center(page).getByLabel('列表', { exact: true }).selectOption('results');
  await expect(sheet(page).locator('th').first()).not.toHaveText('名称');
});

test('T-C-83 optional columns, those not kept shown with the reason, and a template carries them', async ({ page }) => {
  await start(page, await harbour());
  await tab(page, '排名');
  await menu(page, '排名表');
  await center(page).getByRole('button', { name: '列：选择…' }).click();
  for (const column of ['club', 'sex', 'bonus', 'opponentAverage', 'performance']) await center(page).locator(`li[data-column="${column}"] input`).check();
  for (const column of ['nationalTitle', 'nationalRating', 'grade', 'ratingChange']) {
    await expect(center(page).locator('li.off').filter({ hasText: { nationalTitle: '本国称号', nationalRating: '本国等级分', grade: '棋手级别', ratingChange: '等级分变化' }[column] })).toContainText('本版本还没有记录这一项');
  }
  for (const head of ['俱乐部', '性别', '附加分', '对手平均分', '表现分']) await expect(sheet(page).locator('th').filter({ hasText: head })).toHaveCount(1);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '存为模板' }).click();
  const carried = await page.evaluate(() => (JSON.parse(localStorage.getItem('templates')!) as { print: { columns: { standings: string[] } } }[])[0].print.columns.standings);
  expect(carried).toEqual(expect.arrayContaining(['club', 'sex', 'bonus', 'opponentAverage', 'performance']));
});

test('T-C-82 the printed footer names the tie-breaks and how unplayed games count', async ({ page }) => {
  await start(page, await harbour());
  await tab(page, '排名');
  await menu(page, '排名表');
  await print(page);
  const [first] = await paper(page);
  expect(first.text).toContain('破同分：');
  expect(first.text).toContain('未赛对局按 FIDE C.07 第 16.4.1 条处理');
});

test('T04 a round’s set prints exactly what is checked, and the choice is kept', async ({ page }) => {
  await start(page, await harbour());
  await menu(page, '打印本轮全套');
  await center(page).getByLabel('对局卡').uncheck();
  await print(page);
  expect([...new Set((await paper(page)).map((s) => s.list))]).toEqual(['pairings', 'alphaPairings', 'tableTents']);
  await menu(page, '打印本轮全套');
  await expect(center(page).getByLabel('对局卡')).not.toBeChecked();
  await center(page).getByRole('button', { name: '取消' }).click();
  await tab(page, '排名');
  await menu(page, '打印排名全套');
  await print(page);
  await expect.poll(async () => [...new Set((await paper(page)).map((s) => s.list))]).toEqual(['results', 'standings', 'crossTable']);
});

test('the old buttons open their list, and printing the ranking counts as putting it out', async ({ page }) => {
  await start(page, await harbour());
  await page.getByRole('button', { name: '按姓名打印' }).click();
  await expect(center(page).getByLabel('列表', { exact: true })).toHaveValue('alphaPairings');
  await center(page).getByRole('button', { name: '取消' }).click();
  await page.getByRole('button', { name: '打印成绩单' }).click();
  await expect(center(page).getByLabel('列表', { exact: true })).toHaveValue('gameCards');
  await center(page).getByRole('button', { name: '取消' }).click();
  await tab(page, '排名');
  await page.getByRole('button', { name: '打印', exact: true }).click();
  await print(page);
  expect((await paper(page))[0].list).toBe('standings');
  expect(await page.evaluate(() => localStorage.getItem('standingsOutput:T'))).toBeTruthy();
});

test('T02 Chinese names come out in the printed pages', async ({ page }) => {
  await start(page, await harbour());
  await menu(page, '对阵表（按台号）');
  await print(page);
  const text = (await paper(page)).map((s) => s.text).join('');
  for (const name of NAMES.slice(0, 4)) expect(text).toContain(name);
  test.skip(!golden, 'goldens are drawn on macOS');
  await page.emulateMedia({ media: 'print' });
  await expect(page).toHaveScreenshot('pairings-chinese.png', { fullPage: true });
});

test('T06 T-F13 the cross table and a ranking with five tie-breaks', async ({ page }) => {
  await start(page, await harbour());
  await tab(page, '排名');
  await menu(page, '交叉表');
  await print(page);
  expect((await paper(page))[0].orientation).toBe('landscape');
  if (golden) {
    await page.emulateMedia({ media: 'print' });
    await expect(page).toHaveScreenshot('cross-table.png', { fullPage: true });
    await page.emulateMedia({ media: 'screen' });
  }
  await page.evaluate(() => { (window as unknown as { printed: number }).printed = 0; });
  await menu(page, '排名表');
  await print(page);
  await paper(page);
  const heads = await page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('th'), (th) => th.textContent));
  expect(heads.slice(heads.indexOf('积分') + 1).length).toBeGreaterThanOrEqual(5);
  if (golden) {
    await page.emulateMedia({ media: 'print' });
    await expect(page).toHaveScreenshot('standings.png', { fullPage: true });
  }
});

test('T07 150 players by name, in two columns on A4', async ({ page }, info) => {
  const names = Array.from({ length: 150 }, (_, i) => `Player ${String(i + 1).padStart(3, '0')}`);
  const made = await event(1, 150);
  await start(page, made);
  await menu(page, '对阵表（按姓名）');
  await print(page);
  const pages = await paper(page);
  expect(pages.map((p) => p.orientation)).toEqual(pages.map(() => 'portrait'));
  expect(await page.evaluate(() => document.getElementById('print-host')!.shadowRoot!.querySelector('.columns.c2')!.querySelectorAll('table').length)).toBe(2);
  expect(names).toHaveLength(150);
  await page.emulateMedia({ media: 'print' });
  // Making the PDF ends the printing, which takes the pages away: the picture comes first.
  if (golden) await expect(page).toHaveScreenshot('alpha-pairings.png', { fullPage: true });
  const pdf = await page.pdf({ path: info.outputPath('pairings.pdf'), preferCSSPageSize: true, printBackground: true });
  // The paper has as many pages as the preview says: none spill over.
  expect(pdfPages(pdf)).toBe(pages.length);
  if (golden) {
    // The PDF itself, drawn by the system.
    execFileSync('sips', ['-s', 'format', 'png', info.outputPath('pairings.pdf'), '--out', info.outputPath('pairings.png')]);
    expect(readFileSync(info.outputPath('pairings.png'))).toMatchSnapshot('alpha-pairings-pdf.png', { maxDiffPixelRatio: 0.01 });
  }
});

test('R89 slips, check sheet, game cards and certificates hold the event’s figures', async ({ page }) => {
  await start(page, await harbour());
  const read = async (item: string) => {
    await page.evaluate(() => { (window as unknown as { printed: number }).printed = 0; });
    await menu(page, item);
    await print(page);
    return (await paper(page)).map((s) => s.text).join('\n');
  };
  expect(await read('成绩条')).toContain('张明远');
  const check = await read('对阵检查表');
  for (const head of ['白方执色记录', '黑方色差', '是否交手过']) expect(check).toContain(head);
  expect(await read('对局卡')).toContain('签字');
  await tab(page, '排名');
  const certificates = await read('证书');
  expect(certificates).toMatch(/张明远 在T中以 [\d.½]+ 分获得第 \d+ 名。/);
});

test('T-C-159 a print template goes out, comes back the same, maps to a list and prints in a batch', async ({ page }, info) => {
  await start(page, await harbour());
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
  const preview = () => library(page).frameLocator('iframe').locator('section').first();
  await expect(preview()).toContainText('2026-05-02');
  const before = await preview().screenshot();
  await library(page).getByRole('button', { name: '移除' }).click();
  await expect(library(page).getByRole('listbox').getByRole('option')).toHaveCount(1);
  // It comes back with a column this event does not have.
  json.columns = { standings: ['rank', 'name', 'points', 'nationalTitle'] };
  const file = (value: unknown) => ({ name: 'club.print.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(value)) });
  await library(page).locator('input[accept*="json"]').setInputFiles(file({ ...json, columns: {} }));
  await expect(preview()).toContainText('2026-05-02');
  await page.waitForTimeout(200);
  expect((await preview().screenshot()).equals(before)).toBe(true);
  await library(page).locator('input[accept*="json"]').setInputFiles(file(json));
  await expect(library(page).getByText('模板里的“本国称号”列本赛事没有，已略过。')).toBeVisible();
  await expect(library(page).getByRole('listbox').getByRole('option')).toHaveCount(3);
  // The mapped template is what the list is printed with.
  await library(page).getByRole('button', { name: '报表对应' }).click();
  await library(page).getByLabel('排名表').selectOption('俱乐部版 2');
  await library(page).getByRole('button', { name: '关闭' }).click();
  await menu(page, '排名表');
  await expect(sheet(page).locator('th')).toHaveText(['名次', '名称', '积分']);
  await center(page).getByRole('button', { name: '取消' }).click();
  // Three reports as one job.
  await menu(page, '模板库');
  await library(page).getByRole('button', { name: '批量打印' }).click();
  for (const list of ['对阵表（按台号）', '排名表', '交叉表']) await library(page).getByLabel(list).check();
  await library(page).getByLabel('第 3 轮').check();
  await library(page).locator('.batch').getByRole('button', { name: '批量打印' }).click();
  const pages = await paper(page);
  expect(pages.map((p) => p.list)).toEqual(['pairings', 'standings', 'crossTable']);
  await page.emulateMedia({ media: 'print' });
  expect(pdfPages(await page.pdf({ path: info.outputPath('batch.pdf'), preferCSSPageSize: true }))).toBe(3);
});

test('T-C-82 the ranking saved as CSV carries its note, and text can be saved as GBK', async ({ page }) => {
  await start(page, await harbour());
  await tab(page, '排名');
  const csv = await download(page, () => page.getByRole('button', { name: '导出 CSV' }).click());
  const text = readFileSync(csv.path, 'utf8');
  expect(text.replace('\ufeff', '')).toMatch(/^# 破同分：/);
  expect(text).toContain('张明远');
  await menu(page, '排名表');
  await center(page).getByLabel('文本', { exact: true }).check();
  await center(page).getByLabel('用 GBK 编码（给旧软件）').check();
  const gbk = await download(page, () => center(page).getByRole('button', { name: '保存' }).click());
  expect(new TextDecoder('gbk').decode(readFileSync(gbk.path))).toContain('张明远');
});
