// S14 in the web app: undo that lasts, the list of steps and the copies kept.
import { confirmPair } from '../event';
import { expect, test, type Page } from '@playwright/test';
import { close, event, boot, fill, historyOf, keep, like, pairings, result, rows, seeded, side, stored, zh } from './s14';

test.use({ locale: 'zh-CN' });

/** Round 1 paired, three results entered by hand. */
async function three(page: Page) {
  await seeded(page, { paired: 1 });
  await pairings(page);
  for (const [board, value] of ['whiteWins', 'draw', 'blackWins'].entries()) {
    await result(page, board).selectOption(value);
    await expect(result(page, board)).toHaveValue(value);
  }
}
const values = (page: Page) => page.getByRole('combobox', { name: zh.result }).evaluateAll((all) => all.map((s) => (s as HTMLSelectElement).value));
const undo = async (page: Page) => { await page.locator('.content').click({ position: { x: 2, y: 2 } }); await page.keyboard.press('Control+z'); };
const redo = async (page: Page) => { await page.locator('.content').click({ position: { x: 2, y: 2 } }); await page.keyboard.press('Control+y'); };

test('T01: a result entered is there after the page is torn down', async ({ page, context }) => {
  await three(page);
  await expect.poll(() => stored(page)).toContain('blackWins');
  await page.close({ runBeforeUnload: false });
  const again = await context.newPage();
  await again.goto('/');
  await pairings(again);
  await expect(result(again, 0)).toHaveValue('whiteWins');
});

test('T-C-40: after a reload Ctrl+Z still goes back one at a time, and Ctrl+Y forward', async ({ page }) => {
  await three(page);
  await page.reload();
  await pairings(page);
  for (const left of [['whiteWins', 'draw', ''], ['whiteWins', '', ''], ['', '', '']]) {
    await undo(page);
    await expect.poll(async () => (await values(page)).slice(0, 3)).toEqual(left);
  }
  for (const left of [['whiteWins', '', ''], ['whiteWins', 'draw', ''], ['whiteWins', 'draw', 'blackWins']]) {
    await redo(page);
    await expect.poll(async () => (await values(page)).slice(0, 3)).toEqual(left);
  }
});

test('S14-N05 S14-N07: an undo is said in words with a way back, and a step withdrawn alone is one more line', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('draw');
  await result(page, 0).selectOption('whiteWins');
  await undo(page);
  await expect(result(page, 0)).toHaveValue('draw');
  await expect(page.getByRole('status').filter({ hasText: fill(zh.undoneStep, '第 1 轮第 1 台 ½ – ½ → 1 – 0') })).toBeVisible();
  await page.getByRole('button', { name: like(zh.redoKey) }).click();
  await expect(result(page, 0)).toHaveValue('whiteWins');

  const window = await historyOf(page);
  await rows(window, zh.versionsTab).first().click();
  await window.getByRole('button', { name: zh.revertOne }).click();
  await expect(rows(window, zh.versionsTab).first()).toContainText(fill(zh.itemReverted, '第 1 轮第 1 台 ½ – ½ → 1 – 0'));
  await close(window);
  await expect(result(page, 0)).toHaveValue('draw');
});

test('S14-B02: nothing done yet says what will be noted', async ({ page }) => {
  await boot(page);
  await page.getByRole('button', { name: zh.newTournament }).first().click();
  await page.getByRole('textbox').first().fill('秋季公开赛');
  await page.keyboard.press('Enter');
  const window = await historyOf(page);
  await expect(window.getByText(zh.noOperations)).toBeVisible();
});

test('T-C-39 S14-N04: going back to a step asks what goes with it, takes one line, and Ctrl+Z returns', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  for (let board = 0; board < 4; board++) await result(page, board).selectOption('draw');
  await page.evaluate(() => localStorage.setItem('standingsOutput:秋季公开赛', '1'));
  await page.getByRole('button', { name: fill(zh.pairNext, 2) }).first().click();
  await confirmPair(page);
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(2);
  const window = await historyOf(page);
  const list = rows(window, zh.versionsTab);
  const count = await list.count();
  // The first result: the three after it and the pairing go.
  await list.filter({ hasText: fill(zh.itemResult, 1, 1, '') }).last().click();
  await window.getByRole('button', { name: zh.restoreVersion }).click();
  await expect(window.getByRole('alertdialog')).toContainText(fill(zh.goToConfirmPaired, 4, 2));
  await window.getByRole('alertdialog').getByRole('button', { name: zh.restoreVersion }).click();
  await expect(list).toHaveCount(count + 1);
  await close(window);
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(1);
  await undo(page);
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(2);
});

test('S14-N03 T-C-50 S14-E10: back to the end of a round, and a paired round with results is not withdrawn alone', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  for (let board = 0; board < 4; board++) await result(page, board).selectOption('draw');
  await page.evaluate(() => localStorage.setItem('standingsOutput:秋季公开赛', '1'));
  await page.getByRole('button', { name: fill(zh.pairNext, 2) }).first().click();
  await confirmPair(page);
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(2);
  await result(page, 0).selectOption('draw');
  const window = await historyOf(page);
  await rows(window, zh.versionsTab).filter({ hasText: fill(zh.itemPaired, 2, 4) }).click();
  await expect(window.getByRole('button', { name: zh.revertOne })).toBeDisabled();
  await expect(window.getByText(fill(zh.warnEntered, 2, 1))).toBeVisible();
  await window.getByRole('button', { name: fill(zh.returnRound, 1) }).click();
  await expect(window.getByRole('alertdialog')).toContainText(fill(zh.rollbackConfirm, 2));
  await window.getByRole('alertdialog').getByRole('button', { name: zh.beforeStep }).click();
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(1);
  await window.getByRole('tab', { name: zh.snapshotsTab }).click();
  await expect(rows(window, zh.snapshotsTab).first()).toContainText(zh.whyBeforeRestore);
});

test('S14-E09 T-C-49: a result the next round was paired on warns, with three ways on', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  for (let board = 0; board < 4; board++) await result(page, board).selectOption('draw');
  await page.evaluate(() => localStorage.setItem('standingsOutput:秋季公开赛', '1'));
  await page.getByRole('button', { name: fill(zh.pairNext, 2) }).first().click();
  await confirmPair(page);
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds.length)).toBe(2);
  const second = await stored(page).then((s) => JSON.stringify(JSON.parse(s)[0].rounds[1].boards));
  const window = await historyOf(page);
  const first = rows(window, zh.versionsTab).filter({ hasText: fill(zh.itemResult, 1, 1, '') });
  await first.click();
  await window.getByRole('button', { name: zh.revertOne }).click();
  const warning = window.getByRole('alertdialog');
  await expect(warning).toContainText(fill(zh.warnPaired, 2));
  await expect(warning.getByRole('button')).toHaveText([zh.revertAnyway, fill(zh.backBeforePairing, 2), zh.cancel]);
  await expect(warning.getByRole('button', { name: zh.cancel })).toBeFocused();
  await warning.getByRole('button', { name: zh.revertAnyway }).click();
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds[0].boards[0].result ?? null)).toBe(null);
  expect(await stored(page).then((s) => JSON.stringify(JSON.parse(s)[0].rounds[1].boards))).toBe(second);
});

test('T-C-48 S14-E08: one step alone, and the warning when it was changed again', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('operator', '李裁判'));
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('whiteWins');
  await result(page, 1).selectOption('draw');
  await result(page, 0).selectOption('blackWins');
  const window = await historyOf(page);
  const list = rows(window, zh.versionsTab);
  await list.filter({ hasText: '½ – ½' }).click();
  await window.getByRole('button', { name: zh.revertOne }).click();
  await expect.poll(() => stored(page).then((s) => JSON.parse(s)[0].rounds[0].boards[1].result ?? null)).toBe(null);
  await close(window);
  await expect(result(page, 0)).toHaveValue('blackWins');
  await undo(page);
  await expect(result(page, 1)).toHaveValue('draw');

  await historyOf(page);
  await list.filter({ hasText: `${fill(zh.itemResult, 1, 1, '')}${zh.emptyResult} → 1 – 0` }).click();
  await window.getByRole('button', { name: zh.revertOne }).click();
  const warning = window.getByRole('alertdialog');
  await expect(warning).toContainText(like(zh.warnChangedBy));
  await expect(warning).toContainText('李裁判');
  await expect(warning).toContainText(fill(zh.warnRevertTo, zh.emptyResult));
  await warning.getByRole('button', { name: zh.cancel }).click();
  await close(window);
  await expect(result(page, 0)).toHaveValue('blackWins');
});

test('T-C-52: a named step is all that "named only" leaves, and naming is not a step', async ({ page }) => {
  await three(page);
  const window = await historyOf(page);
  const list = rows(window, zh.versionsTab);
  const count = await list.count();
  await list.first().click();
  await window.getByRole('button', { name: zh.nameVersion }).click();
  await window.getByRole('textbox', { name: zh.versionName }).fill('第 5 轮发布版');
  await window.getByRole('textbox', { name: zh.versionName }).press('Enter');
  await expect(list.first()).toContainText('第 5 轮发布版');
  await window.getByRole('checkbox', { name: zh.onlyNamed }).check();
  await expect(list).toHaveCount(1);
  await window.getByRole('checkbox', { name: zh.onlyNamed }).uncheck();
  await expect(list).toHaveCount(count);
});

test('T-C-47 S14-N06: looking at an earlier version says so and changes nothing', async ({ page }) => {
  await three(page);
  const before = await stored(page);
  const window = await historyOf(page);
  await rows(window, zh.versionsTab).last().click();
  await expect(window.getByText(like(zh.previewing))).toBeVisible();
  await expect(window.getByRole('region', { name: like(zh.previewing) }).getByRole('listitem').first()).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(window.getByText(like(zh.previewing))).toBeHidden();
  await expect(window).toBeVisible();
  expect(await stored(page)).toBe(before);
});

test('S14-N01 T-C-44: a copy is restored after asking, keeps one of now, and Ctrl+Z returns', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('draw');
  await keep(page);
  await result(page, 0).selectOption('blackWins');
  const window = await historyOf(page, 'snapshots');
  const list = rows(window, zh.snapshotsTab);
  const count = await list.count();
  await list.filter({ hasText: zh.whyManual }).getByRole('button', { name: zh.restore }).click();
  await expect(window.getByRole('alertdialog')).toContainText(like(zh.restoreConfirm));
  await window.getByRole('alertdialog').getByRole('button', { name: zh.restore }).click();
  await expect(list.first()).toContainText(zh.whyBeforeRestore);
  expect(await list.count()).toBe(count + 1);
  await window.getByRole('tab', { name: zh.versionsTab }).click();
  await expect(rows(window, zh.versionsTab).first()).toContainText(like(zh.itemRestored));
  await close(window);
  await expect(result(page, 0)).toHaveValue('draw');
  await undo(page);
  await expect(result(page, 0)).toHaveValue('blackWins');
});

test('T-C-43: undoing past a publication says the pages stay, and asks no server', async ({ page }) => {
  const asked: string[] = [];
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('draw');
  // Published pages are written from the ranking.
  await page.getByRole('tab', { name: zh.standings }).click();
  await page.getByRole('button', { name: zh.publishPage }).click();
  page.on('request', (request) => { if (/^https?:/.test(request.url()) && !request.url().startsWith(new URL(page.url()).origin)) asked.push(request.url()); });
  await undo(page);
  await expect(page.getByRole('status').filter({ hasText: zh.publishedStays })).toBeVisible();
  expect(asked).toEqual([]);
});

test('T-F12: settings and events survive a new version of the store', async ({ page }) => {
  await page.addInitScript(() => { if (!sessionStorage.getItem('set')) { localStorage.setItem('language', 'zh'); localStorage.setItem('snapshotMinutes', '7'); sessionStorage.setItem('set', '1'); } });
  // As the version before wrote it: no number of its own, no format.
  const { id: _id, format: _format, ...old } = await event({ name: '旧赛事', paired: 1 });
  // The database as the version before left it: one store, no history.
  await page.route('**/blank', (route) => route.fulfill({ body: '<p>blank</p>', contentType: 'text/html' }));
  await page.goto('/blank');
  await page.evaluate((made) => new Promise<void>((done) => {
    const request = indexedDB.open('ason-chess-manager', 1);
    request.onupgradeneeded = () => request.result.createObjectStore('state');
    request.onsuccess = () => {
      const transaction = request.result.transaction('state', 'readwrite');
      transaction.objectStore('state').put([made], 'all');
      transaction.oncomplete = () => { request.result.close(); done(); };
    };
  }), old as unknown as Record<string, unknown>);
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: '旧赛事' })).toBeVisible();
  await side(page).getByRole('button', { name: zh.appSettings }).click();
  await expect(page.getByLabel(zh.snapshotEvery)).toHaveValue('7');
  await side(page).getByRole('button', { name: '旧赛事' }).click();
  const window = await historyOf(page, 'snapshots');
  await expect(rows(window, zh.snapshotsTab).first()).toContainText(zh.whyBeforeUpgrade);
  // Every field is as it was, beside the number and format it has been given.
  const [{ id: _now, format: _new, ...after }] = JSON.parse(await stored(page)) as [Record<string, unknown>];
  // What is stored has none of what is only worked out for the screen.
  expect(JSON.parse(JSON.stringify(old))).toMatchObject(after);
  for (const key of ['name', 'players', 'rounds', 'info', 'tieBreaks', 'card', 'byeRules']) expect(after).toHaveProperty(key);
});


test('S14 undo past the listed steps: nothing breaks, and redo brings the event back', async ({ page }) => {
  const failures: string[] = [];
  page.on('pageerror', (error) => failures.push(error.message));
  await seeded(page);
  await undo(page);
  await expect(page.getByRole('heading', { level: 1, name: '秋季公开赛' })).toBeHidden();
  await page.keyboard.press('Control+y');
  await expect(page.getByRole('heading', { level: 1, name: '秋季公开赛' })).toBeVisible();
  expect(failures).toEqual([]);
});
