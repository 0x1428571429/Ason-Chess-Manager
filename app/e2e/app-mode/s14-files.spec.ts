// S14 in the web app: more than one tournament, the files of one, the second
// window, and what goes wrong with the store.
import { confirmPair, passChecks } from '../event';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../../src/lib/api';
import { alter, boot, bring, close, event, fill, historyOf, keep, like, pairings, result, rows, seeded, side, stored, windowNamed, zh } from './s14';

test.use({ locale: 'zh-CN' });

const archive = (page: Page) => page.getByRole('button', { name: zh.archive, exact: true }).click();
const files = async (page: Page) => { await side(page).getByRole('button', { name: zh.fileMenu }).click(); return windowNamed(page, zh.fileMenu); };
const json = (made: unknown) => ({ name: 'event.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(made)) });
const at = (page: Page, i = 0) => stored(page).then((s) => (JSON.parse(s) as Tournament[])[i]!);
/** The same event as a second desk changed it. */
function other(made: Tournament, change: (copy: Tournament) => void) {
  const copy = structuredClone(made);
  change(copy);
  return copy;
}
/** Puts code ahead of the worker's own, to make its store fail. */
const patch = (page: Page, code: string) => page.route(/webApp\.worker.*\.js/, async (route) => {
  const response = await route.fetch();
  await route.fulfill({ response, body: `${code}\n${await response.text()}` });
});

test('T07 S14-N02: an archived event says so, takes no result until it is taken out again', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  await archive(page);
  await expect(page.getByRole('status').filter({ hasText: zh.archivedBanner })).toBeVisible();
  await expect(result(page, 0)).toBeDisabled();
  const before = await stored(page);
  const window = await files(page);
  await window.getByLabel(zh.importEvent).setInputFiles(json(await at(page)));
  await window.getByRole('button', { name: zh.importOver }).click();
  await expect(window.getByRole('alert')).toHaveText(zh.archived);
  expect(await stored(page)).toBe(before);
  await close(window);
  await page.getByRole('button', { name: zh.unarchive }).click();
  await result(page, 0).selectOption('draw');
  await expect(result(page, 0)).toHaveValue('draw');
});

test('S14-E05: a file of a later format is only read, and left as it was', async ({ page }) => {
  await boot(page);
  const made = { ...await event({ paired: 1, id: 'later' }), format: 2 };
  await bring(page, made);
  await expect(page.getByRole('status').filter({ hasText: zh.newerBanner })).toBeVisible();
  await expect(page.getByRole('button', { name: zh.upgradeApp })).toBeVisible();
  await pairings(page);
  await expect(result(page, 0)).toBeDisabled();
  const before = await stored(page);
  const window = await files(page);
  await window.getByLabel(zh.importEvent).setInputFiles(json(made));
  await window.getByRole('button', { name: zh.importOver }).click();
  await expect(window.getByRole('alert')).toHaveText(zh.newerFormat);
  expect(await stored(page)).toBe(before);
});

test('S14-B01: an event over for 30 days is not offered for the archive, one over for 31 is', async ({ page }) => {
  const ago = (days: number) => {
    const day = new Date();
    day.setDate(day.getDate() - days);
    return [day.getFullYear(), day.getMonth() + 1, day.getDate()].map((n) => String(n).padStart(2, '0')).join('-');
  };
  const offer = page.getByRole('status').filter({ hasText: zh.archiveSuggestion });
  await seeded(page, { name: '三十天', endDate: ago(30) });
  await expect(offer).toBeHidden();
  await bring(page, await event({ name: '三十一天', endDate: ago(31) }));
  await expect(offer).toBeVisible();
});

test('T08: two events each keep their section and how far down they were read', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 420 });
  await seeded(page, { name: '甲组', players: 40, paired: 1 });
  await bring(page, await event({ name: '乙组', players: 8, paired: 1 }));
  await page.keyboard.press('Control+1');
  await expect(page.getByRole('heading', { level: 1, name: '甲组' })).toBeVisible();
  await pairings(page);
  await page.locator('.content').evaluate((e) => { e.scrollTop = 200; });
  await page.keyboard.press('Control+2');
  await expect(page.getByRole('heading', { level: 1, name: '乙组' })).toBeVisible();
  await page.getByRole('tab', { name: zh.standings }).click();
  await page.keyboard.press('Control+1');
  await expect(page.getByRole('tab', { name: zh.pairings })).toHaveAttribute('aria-selected', 'true');
  expect(await page.locator('.content').evaluate((e) => e.scrollTop)).toBe(200);
  await page.keyboard.press('Control+2');
  await expect(page.getByRole('tab', { name: zh.standings })).toHaveAttribute('aria-selected', 'true');
});

test('T-R2-07: a deleted event waits in the bin, and goes for good only by its first two characters', async ({ page }) => {
  await seeded(page, { name: '甲组公开赛' });
  await bring(page, await event({ name: '乙组公开赛' }));
  const remove = async () => {
    await page.getByRole('tab', { name: zh.settings }).click();
    await page.getByRole('button', { name: zh.deleteTournament }).click();
    await page.getByRole('alertdialog').or(page.getByRole('dialog')).getByRole('button', { name: zh.deleteTournament }).click();
  };
  await remove();
  await side(page).getByRole('button', { name: fill(zh.recycleBin, 1) }).click();
  const bin = windowNamed(page, fill(zh.recycleBin, 1));
  await bin.getByRole('button', { name: zh.restore }).click();
  await expect(side(page).getByRole('button', { name: '乙组公开赛' })).toBeVisible();
  await page.keyboard.press('Escape');
  await side(page).getByRole('button', { name: '乙组公开赛' }).click();
  await remove();
  await side(page).getByRole('button', { name: fill(zh.recycleBin, 1) }).click();
  await bin.getByRole('button', { name: zh.deleteForGood }).click();
  const typed = bin.getByRole('textbox', { name: fill(zh.typeToDeleteConfirm, '乙组') });
  await typed.fill('甲组');
  await typed.press('Enter');
  await expect(bin.getByRole('alert')).toHaveText(zh.notConfirmed);
  await typed.fill('乙组');
  await typed.press('Enter');
  await expect.poll(() => stored(page).then((s) => (JSON.parse(s) as Tournament[]).map((t) => t.name))).toEqual(['甲组公开赛']);
});

test('T-C-150: comparing lists what differs, merging takes what is ticked, and the same again gives the same', async ({ page }) => {
  await boot(page);
  const made = await event({ paired: 1, id: 'ev' });
  await bring(page, made);
  const theirs = other(made, (t) => { t.players[0]!.rating = 2001; t.rounds[0]!.boards[0]!.result = 'draw'; t.info.arbiter = '裁判乙'; });
  let window = await files(page);
  await window.getByLabel(zh.compareFiles).setInputFiles(json(made));
  await expect(window.getByText(zh.noDifferences)).toBeVisible();
  await window.getByLabel(zh.compareFiles).setInputFiles(json(theirs));
  const list = window.getByRole('region', { name: zh.differencesTitle }).getByRole('listitem');
  await expect(list).toHaveCount(3);
  await list.filter({ hasText: '2001' }).getByRole('checkbox').check();
  await list.filter({ hasText: '½ – ½' }).getByRole('checkbox').check();
  await window.getByRole('button', { name: fill(zh.mergeSelected, 2) }).click();
  await expect.poll(async () => (await at(page)).players[0]!.rating).toBe(2001);
  const merged = await at(page);
  expect([merged.rounds[0]!.boards[0]!.result, merged.info.arbiter]).toEqual(['draw', made.info.arbiter]);
  await window.getByLabel(zh.compareFiles).setInputFiles(json(theirs));
  await expect(list).toHaveCount(1);
  await close(window);
  window = await files(page);
  await window.getByLabel(zh.importEvent).setInputFiles(json(theirs));
  await expect(window.getByRole('alertdialog')).toContainText(fill(zh.importSame, made.name));
});

test('S14-E13: two different events are compared only after asking', async ({ page }) => {
  await seeded(page, { id: 'ev' });
  const window = await files(page);
  await window.getByLabel(zh.compareFiles).setInputFiles(json(await event({ name: '另一场', id: 'other' })));
  await expect(window.getByRole('alertdialog')).toContainText(zh.notSameConfirm);
});

test('S14-E14: a round paired differently is not merged', async ({ page }) => {
  await boot(page);
  const made = await event({ paired: 1, id: 'ev' });
  await bring(page, made);
  const before = await stored(page);
  const window = await files(page);
  await window.getByLabel(zh.compareFiles).setInputFiles(json(other(made, (t) => {
    const board = t.rounds[0]!.boards[0]!;
    [board.white, board.black] = [board.black!, board.white];
  })));
  await expect(window.getByRole('alert')).toHaveText(fill(zh.mergePairingError, 1));
  for (const box of await window.getByRole('region', { name: zh.differencesTitle }).getByRole('checkbox').all()) await expect(box).toBeDisabled();
  expect(await stored(page)).toBe(before);
});

test('S14-E03 T-C-152: a second window only looks, and shows within a second what the first enters', async ({ page, context }) => {
  await seeded(page, { players: 60, paired: 1 });
  await pairings(page);
  const second = await context.newPage();
  await second.setViewportSize({ width: 1280, height: 420 });
  await second.goto('/');
  await expect(second.getByRole('status').filter({ hasText: zh.readOnlyBanner })).toBeVisible();
  await expect(second.getByRole('button', { name: zh.switchWindow })).toBeVisible();
  await pairings(second);
  await second.locator('.content').evaluate((e) => { e.scrollTop = 150; });
  await result(page, 0).selectOption('whiteWins');
  await expect(result(second, 0)).toHaveValue('whiteWins', { timeout: 1000 });
  expect(await second.locator('.content').evaluate((e) => e.scrollTop)).toBe(150);
  // Headless windows take no focus: only that the ask goes through is seen.
  await second.getByRole('button', { name: zh.switchWindow }).click();
  // Trying to write there changes nothing and says where the event is open.
  await result(second, 1).selectOption('draw');
  await expect(second.getByRole('alert').filter({ hasText: zh.alreadyOpen })).toBeVisible();
  expect((await at(page)).rounds[0]!.boards[1]!.result ?? null).toBe(null);
});

// The offline cache would answer for the worker before the patch could.
test.describe(() => { test.use({ serviceWorkers: 'block' });
test('S14-E07: a list of steps that cannot be read says so, and the copies still restore', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('draw');
  await keep(page);
  await result(page, 0).selectOption('blackWins');
  await expect.poll(() => stored(page)).toContain('blackWins');
  let window = await historyOf(page, 'snapshots');
  const count = await rows(window, zh.snapshotsTab).count();
  await patch(page, "{ const all = IDBObjectStore.prototype.getAll; IDBObjectStore.prototype.getAll = function (...a) { if (this.name === 'journal') throw new Error('stub'); return all.apply(this, a); }; }");
  await page.reload();
  await pairings(page);
  window = await historyOf(page);
  await expect(window.getByRole('alert')).toHaveText(zh.historyReadError);
  await expect(window.getByRole('button', { name: zh.retry })).toBeVisible();
  await window.getByRole('tab', { name: zh.snapshotsTab }).click();
  await expect(rows(window, zh.snapshotsTab)).toHaveCount(count);
  await rows(window, zh.snapshotsTab).filter({ hasText: zh.whyManual }).getByRole('button', { name: zh.restore }).click();
  await window.getByRole('alertdialog').getByRole('button', { name: zh.restore }).click();
  await expect.poll(async () => (await at(page)).rounds[0]!.boards[0]!.result).toBe('draw');
});
});

test('S14 damaged data: it says when the last good copy is from, and puts it back', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await keep(page);
  await alter(page, 'all[0].rounds[0].boards[0].white = 999; return all;');
  await page.reload();
  await expect(page.getByRole('alert').filter({ hasText: like(zh.damagedError) })).toBeVisible();
  await page.getByRole('button', { name: zh.recoverSnapshot }).click();
  await expect(page.getByRole('heading', { level: 1, name: '秋季公开赛' })).toBeVisible();
  await expect.poll(async () => (await at(page)).rounds[0]!.boards[0]!.white).not.toBe(999);
});

test('S14 full disk: what could not be saved is said, and stays said', async ({ page }) => {
  await patch(page, "{ const put = IDBObjectStore.prototype.put; IDBObjectStore.prototype.put = function (v, ...a) { if (this.name === 'state' && (JSON.stringify(v) ?? '').includes('whiteWins')) throw new DOMException('full', 'QuotaExceededError'); return put.call(this, v, ...a); }; }");
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('whiteWins');
  await expect(page.getByRole('alert').filter({ hasText: zh.saveError }).first()).toBeVisible();
});

test('T05 second copy: a folder is written to, and losing it is said without stopping the saving', async ({ page }) => {
  await page.addInitScript(() => {
    (window as unknown as { showDirectoryPicker: unknown }).showDirectoryPicker = async () => (await navigator.storage.getDirectory()).getDirectoryHandle('copy', { create: true });
  });
  await seeded(page, { paired: 1 });
  await side(page).getByRole('button', { name: zh.appSettings }).click();
  await expect(page.getByText(zh.backupHint)).toBeVisible();
  await page.getByRole('button', { name: zh.chooseFolder }).click();
  const kept = () => page.evaluate(async () => {
    const folder = await (await navigator.storage.getDirectory()).getDirectoryHandle('copy').catch(() => null) as unknown as { keys: () => AsyncIterable<string> } | null;
    const names: string[] = [];
    if (folder) for await (const name of folder.keys()) names.push(name);
    return names.length;
  });
  await side(page).getByRole('button', { name: '秋季公开赛' }).click();
  await keep(page);
  await expect.poll(kept).toBeGreaterThan(0);
  await page.evaluate(async () => (await navigator.storage.getDirectory()).removeEntry('copy', { recursive: true }));
  await keep(page);
  await expect(page.getByRole('button', { name: zh.backupError })).toBeVisible();
  // The data itself is still written.
  await pairings(page);
  await result(page, 0).selectOption('draw');
  await expect.poll(async () => (await at(page)).rounds[0]!.boards[0]!.result).toBe('draw');
});

test('T-C-03: with no network a tournament is run to its ninth round, printed and exported', async ({ page, context }) => {
  test.slow();
  await boot(page);
  const made = await event({ players: 12, rounds: 9 });
  made.players.forEach((p, i) => { p.latinName = `Player ${String.fromCharCode(65 + i)}`; });
  await bring(page, made);
  await page.evaluate(() => localStorage.setItem('standingsOutput:秋季公开赛', '1'));
  await context.setOffline(true);
  const failures: string[] = [];
  page.on('pageerror', (error) => failures.push(error.message));
  await pairings(page);
  for (let round = 1; round <= 9; round++) {
    // The ranking of the round before has been put out.
    await page.evaluate((done) => localStorage.setItem('standingsOutput:秋季公开赛', String(done)), round - 1);
    await page.getByRole('button', { name: fill(zh.pairNext, round) }).first().click();
    await confirmPair(page);
    await expect.poll(async () => (await at(page)).rounds.length).toBe(round);
    for (let board = 0; board < 6; board++) await result(page, board).selectOption('draw');
  }
  await page.getByRole('tab', { name: zh.standings }).click();
  await expect(page.getByRole('row')).toHaveCount(13);
  await page.getByRole('button', { name: zh.print }).first().click();
  await page.keyboard.press('Escape');
  await page.getByRole('tab', { name: zh.settings }).click();
  await page.getByRole('button', { name: 'TRF16', exact: true }).click();
  await passChecks(page);
  const download = page.waitForEvent('download');
  await page.getByRole('alertdialog').getByRole('button', { name: zh.exportTitle }).click();
  await download;
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(failures).toEqual([]);
});

test('S14 S14-N03: a step with no pairing after it is gone to after saying how many go', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  for (let board = 0; board < 3; board++) await result(page, board).selectOption('draw');
  const window = await historyOf(page);
  await rows(window, zh.versionsTab).filter({ hasText: fill(zh.itemResult, 1, 1, '') }).click();
  await window.getByRole('button', { name: zh.restoreVersion }).click();
  await expect(window.getByRole('alertdialog')).toContainText(fill(zh.goToConfirm, 2));
});
