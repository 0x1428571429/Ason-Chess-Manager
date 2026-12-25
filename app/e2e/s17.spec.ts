// S17, publication to the AsonChess app, against the stand-in service
// ('publish.fake'). Invented players only.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { zh } from '../src/locales/office/zh';
import { zh as quality } from '../src/locales/quality/zh';
import type { Tournament } from '../src/lib/api';
import { at, fx } from './fx';
import { entry, f7, open, result, passChecks } from './event';

const FAKE = { 'publish.fake': '1', 'publish.account': 'arbiter-a' };
const fill = (text: string, n: unknown = '', m: unknown = '') => text.replace('{n}', String(n)).replace('{m}', String(m));

/** FX-14: FX-02 after round 5, named as the cases name it. */
function event(name = '2026 汕头公开赛', rounds = 5): Tournament {
  const t = at(rounds);
  t.name = name;
  t.info.startDate = '2026-12-20';
  t.info.endDate = '2026-12-24';
  t.players[4]!.name = '杨某某';
  t.players[6]!.name = '张某某';
  return t;
}

async function start(page: Page, t = event(), stored: Record<string, string> = FAKE) {
  const made = await fx(t);
  await open(page, made, stored);
  return made;
}

const menu = async (page: Page, item: string) => {
  await page.getByRole('button', { name: zh.ofMenu, exact: true }).click();
  await page.getByRole('menuitem', { name: item }).click();
};
const dialog = (page: Page) => page.getByRole('dialog', { name: zh.ofPublishTitle });
const cloud = (page: Page) => page.locator('button.cloud');
const service = <T>(page: Page, call: object) =>
  page.evaluate((c) => (window as unknown as { __publish: (c: object) => Promise<unknown> }).__publish(c), call) as Promise<T>;
interface View { state: string; snapshot: { rounds: { games: { result: string | null }[] }[] } | null }

async function publish(page: Page) {
  await menu(page, zh.ofPublish);
  await dialog(page).getByRole('button', { name: zh.ofPublish, exact: true }).click();
  await passChecks(page);
  await expect(cloud(page)).toContainText('✓');
  return (await dialog(page).locator('.link').textContent())!;
}
const close = (page: Page) => page.getByRole('dialog').getByRole('button', { name: '关闭', exact: true }).click();

test('S17 T-C-59 a title without a year is asked for one, filled in', async ({ page }) => {
  await start(page, event('汕头公开赛'));
  await menu(page, zh.ofPublish);
  await dialog(page).getByRole('button', { name: zh.ofPublish, exact: true }).click();
  await passChecks(page);
  await expect(dialog(page)).toContainText(quality.qcP12);
  await expect(dialog(page).getByRole('textbox', { name: zh.ofTitle })).toHaveValue('2026 汕头公开赛');
  await dialog(page).getByRole('button', { name: zh.ofWithTitle }).click();
  await expect(cloud(page)).toContainText('✓');
  await expect(page.locator('h1')).toHaveText('2026 汕头公开赛');
});

test('S17 T-C-55 S17 T-C-56 S17-E02 the same title is stopped, with the year or month offered', async ({ page }) => {
  const made = await fx(event('俱乐部快棋赛'));
  const first = made.saved()[0] as Tournament;
  made.send('load', { all: [{ ...first, id: 'one' }, { ...first, id: 'two' }] });
  await open(page, made, FAKE);
  await service(page, { op: 'site', change: { kind: 'publish', account: 'arbiter-a', internalId: 'old', meta: { title: '俱乐部快棋赛' }, at: 1 } });
  await menu(page, zh.ofPublish);
  await dialog(page).getByRole('button', { name: zh.ofPublish, exact: true }).click();
  await passChecks(page);
  const refused = dialog(page).getByRole('alertdialog');
  await expect(refused).toContainText(zh.ofSameMine);
  await expect(refused.getByRole('button', { name: zh.ofAdopt })).toBeVisible();
  await expect(refused.getByRole('button', { name: /^加上月份：2026 年 12 月 俱乐部快棋赛$/ })).toBeVisible();
  await refused.getByRole('button', { name: '加上年份：2026 俱乐部快棋赛' }).click();
  await expect(cloud(page)).toContainText('✓');
  await expect(page.locator('h1')).toHaveText('2026 俱乐部快棋赛');
});

test('S17 T-C-57 another account’s event cannot be taken over', async ({ page }) => {
  await start(page);
  await service(page, { op: 'site', change: { kind: 'publish', account: 'arbiter-b', internalId: 'theirs', meta: { title: '2026 汕头公开赛', publisher: '汕头棋协' }, at: 1 } });
  await menu(page, zh.ofPublish);
  await dialog(page).getByRole('button', { name: zh.ofPublish, exact: true }).click();
  await passChecks(page);
  const refused = dialog(page).getByRole('alertdialog');
  await expect(refused).toContainText(zh.ofSameOther);
  await expect(refused).toContainText('汕头棋协');
  await expect(refused.getByRole('button', { name: zh.ofAdopt })).toHaveCount(0);
});

test('S17 T03 a published result is at the service within three seconds; T-C-97 changed and published again', async ({ page }) => {
  const t = event('2026 汕头公开赛', 4);
  const made = await fx(t, { next: true });
  made.send('publish_round', { index: 0, round: 5 });
  await open(page, made, FAKE);
  const link = await publish(page);
  await close(page);
  await f7(page);
  await result(page, 1).click();
  await page.keyboard.press('1');
  await page.keyboard.press('Escape');
  await expect(entry(page)).toBeHidden();
  await expect(cloud(page)).toContainText(fill(zh.ofChanges, 1));
  const began = Date.now();
  await cloud(page).click();
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(cloud(page)).toContainText('✓');
  expect(Date.now() - began).toBeLessThan(3000);
  const seen = await service<View>(page, { op: 'view', number: `acm-${link.split('/').at(-1)}` });
  expect(seen.snapshot!.rounds[4]!.games[0]!.result).toBe('whiteWins');
});

test('S17-N02 the published data is checked', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-12-24T14:32:00'));
  await start(page);
  await publish(page);
  await dialog(page).getByRole('button', { name: zh.ofCheck }).click();
  await expect(dialog(page)).toContainText(fill(zh.ofLatest, 5, '14:32'));
});

test('S17 S17-E06 T-C-126 withdrawing asks first, and publishing again keeps the link', async ({ page }) => {
  await start(page);
  const link = await publish(page);
  const number = `acm-${link.split('/').at(-1)}`;
  await dialog(page).getByRole('button', { name: zh.ofWithdraw }).click();
  await expect(dialog(page)).toContainText('撤回后，AsonChess App 里这场比赛会显示‘裁判已撤回’，关注的人不再收到推送。已上传到 chess-results 的不受影响。确定撤回吗？');
  await dialog(page).getByRole('alertdialog').getByRole('button', { name: zh.ofWithdraw }).click();
  await expect(cloud(page)).toContainText(zh.ofWithdrawn);
  expect((await service<View>(page, { op: 'view', number })).state).toBe('withdrawn');
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(cloud(page)).toContainText('✓');
  await expect(dialog(page).locator('.link')).toHaveText(link);
});

test('S17 S17-E04 T-C-96 deleted on the site: it says so and gives a new link', async ({ page }) => {
  await start(page);
  const link = await publish(page);
  await service(page, { op: 'site', change: { kind: 'delete', account: 'arbiter-a', number: `acm-${link.split('/').at(-1)}`, at: Date.parse('2026-12-20T12:00:00Z') } });
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(dialog(page)).toContainText(fill(zh.ofDeleted, '12-20'));
  await dialog(page).getByRole('button', { name: zh.ofRenew }).click();
  await passChecks(page);
  await expect(dialog(page).locator('.link')).not.toHaveText(link);
});

test('S17 T-C-54 an upload that times out is tried again under the same number', async ({ page }) => {
  await start(page);
  await service(page, { op: 'network', online: true, timeouts: 1 });
  await menu(page, zh.ofPublish);
  await dialog(page).getByRole('button', { name: zh.ofPublish, exact: true }).click();
  await passChecks(page);
  await expect(dialog(page)).toContainText(zh.ofTimeout);
  const link = await dialog(page).locator('.link').textContent();
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(cloud(page)).toContainText('✓');
  await expect(dialog(page).locator('.link')).toHaveText(link!);
});

test('S17 T05 S17-E01 S17-E05 T-C-125 offline changes queue and go out when the network is back', async ({ page, context }) => {
  const made = await fx(event('2026 汕头公开赛', 4), { next: true });
  made.send('publish_round', { index: 0, round: 5 });
  await open(page, made, FAKE);
  await publish(page);
  await dialog(page).getByLabel(zh.ofAuto).click();
  await expect(dialog(page).getByLabel(zh.ofAuto)).toBeChecked();
  await close(page);
  await context.setOffline(true);
  await expect(cloud(page)).toContainText(zh.ofOffline);
  await expect(cloud(page)).toHaveCSS('color', 'rgb(154, 103, 0)');
  await f7(page);
  for (const board of [1, 2, 3]) {
    await result(page, board).click();
    await page.keyboard.press('1');
    await page.waitForTimeout(400);
  }
  await page.keyboard.press('Escape');
  await cloud(page).click();
  const line = dialog(page).locator('.publish-status');
  await expect(line).toContainText(fill(zh.ofQueued, 3));
  await expect(line).toHaveCSS('color', 'rgb(201, 52, 0)');
  await context.setOffline(false);
  await expect(cloud(page)).toContainText('✓', { timeout: 5000 });
  await expect(cloud(page)).toHaveCSS('color', 'rgb(26, 127, 55)');
  await expect(line).toHaveCSS('color', 'rgb(26, 127, 55)');
});

test('S17 S17-N03 T-C-98 after the last result the final ranking is offered', async ({ page }) => {
  const t = event('2026 汕头公开赛', 8);
  t.roundsPlanned = 9;
  const made = await fx(t, { next: true });
  made.send('publish_round', { index: 0, round: 9 });
  const boards = (made.saved()[0] as Tournament).rounds[8]!.boards.length;
  for (let board = 1; board < boards; board++) made.set(9, board, 'draw');
  await open(page, made, FAKE);
  await publish(page);
  await close(page);
  await f7(page);
  await result(page, boards).click();
  await page.keyboard.press('1');
  await page.keyboard.press('Escape');
  const asked = page.getByRole('alertdialog', { name: zh.ofFinalAsk });
  await expect(asked.getByRole('button', { name: zh.ofLater })).toBeVisible();
  await asked.getByRole('button', { name: zh.ofPublishFinal }).click();
  await expect(cloud(page)).toContainText('✓');
});

test('S17 T-C-98 turning automatic publication on publishes at once', async ({ page }) => {
  await start(page);
  await menu(page, zh.ofPublish);
  await dialog(page).getByLabel(zh.ofAuto).click();
  await expect(cloud(page)).toContainText('✓');
  await expect(dialog(page).locator('.link')).toBeVisible();
});

test('S17 T-C-98 with automatic publication on, the last round goes out unasked', async ({ page }) => {
  const t = event('2026 汕头公开赛', 8);
  t.roundsPlanned = 9;
  const made = await fx(t, { next: true });
  made.send('publish_round', { index: 0, round: 9 });
  const boards = (made.saved()[0] as Tournament).rounds[8]!.boards.length;
  for (let board = 1; board < boards; board++) made.set(9, board, 'draw');
  await open(page, made, FAKE);
  await menu(page, zh.ofPublish);
  await dialog(page).getByLabel(zh.ofAuto).click();
  await expect(cloud(page)).toContainText('✓');
  await close(page);
  await f7(page);
  await result(page, boards).click();
  await page.keyboard.press('1');
  await page.keyboard.press('Escape');
  await expect(cloud(page)).toContainText('✓');
  await expect(page.getByRole('alertdialog', { name: zh.ofFinalAsk })).toHaveCount(0);
});

test('S17 S17-N04 T-C-99 print and the IT3 say which versions paired which rounds', async ({ page }) => {
  const t = event();
  t.office = { roundVersions: Object.fromEntries(t.rounds.map((_, i) => [String(i + 1), { program: i < 3 ? '0.1.0' : '1.4.2', engine: '0.5.0' }])) };
  await start(page, t, {});
  await page.getByRole('button', { name: zh.ofReports, exact: true }).click();
  await passChecks(page);
  const centre = page.getByRole('dialog', { name: zh.rpTitle });
  await centre.getByLabel(zh.rpIt3).check();
  const download = page.waitForEvent('download');
  await centre.getByRole('button', { name: zh.rpMake }).click();
  const it3 = readFileSync((await (await download).path())!, 'utf8');
  expect(it3).toContain('rounds 1–3');
  expect(it3).toContain('rounds 4–5');
  expect(it3).not.toContain('Open Swiss Manager');
});

test('S17 without the service nothing is sent, and it says so', async ({ page }) => {
  await start(page, event(), {});
  await menu(page, zh.ofPublish);
  await expect(dialog(page)).toContainText(zh.ofNoService);
  await expect(dialog(page).getByRole('button', { name: zh.ofPublish, exact: true })).toBeDisabled();
});

const results = (page: Page) => page.getByRole('dialog', { name: zh.crTitle });

test('S17 an account without the right is told so, and an event in the bin can be restored', async ({ page }) => {
  await start(page);
  const link = await publish(page);
  await expect(dialog(page)).toContainText(zh.ofShown);
  const account = dialog(page).getByRole('textbox', { name: zh.ofAccount });
  await account.fill('arbiter-b');
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(dialog(page)).toContainText(zh.ofNotAllowed);
  await account.fill('arbiter-a');
  await service(page, { op: 'site', change: { kind: 'trash', account: 'arbiter-a', number: `acm-${link.split('/').at(-1)}`, at: Date.now() } });
  await dialog(page).getByRole('button', { name: zh.ofUpdate }).click();
  await passChecks(page);
  await expect(dialog(page)).toContainText(zh.ofInBin);
  await dialog(page).getByRole('button', { name: zh.ofRestore }).click();
  await expect(cloud(page)).toContainText('✓');
  await expect(dialog(page).locator('.link')).toHaveText(link);
});

test('S17 S17-E09 automatic upload asks for chess-results’ credential and sends no request', async ({ page }) => {
  await start(page, event(), {});
  await menu(page, zh.crTitle);
  const requests: string[] = [];
  page.on('request', (r) => { if (!r.url().startsWith('data:') && !r.url().startsWith('blob:')) requests.push(r.url()); });
  await results(page).getByRole('button', { name: zh.crUpload }).click();
  await expect(results(page)).toContainText('自动上传需要 chess-results 发放的凭据。现在可以导出 XML 后手工上传。');
  await expect(results(page).getByRole('button', { name: zh.crExport })).toBeVisible();
  expect(requests).toEqual([]);
});

test('S17 T-C-29 T-C-61 S17-E03 the file carries the event, warns of what is missing and remembers an upload', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-12-20T12:00:00'));
  await start(page, event(), { 'publish.account': 'arbiter-a' });
  await menu(page, zh.crTitle);
  await results(page).getByLabel(zh.crRatedFide).selectOption('yes');
  const first = page.waitForEvent('download');
  await results(page).getByRole('button', { name: zh.crExport }).click();
  await passChecks(page);
  const xml = readFileSync((await (await first).path())!, 'utf8');
  expect(xml).toContain('<ratedFide>1</ratedFide>');
  await expect(results(page)).toContainText(fill(zh.crMissing, `${zh.crEvent}, ${zh.crRatedNational}`));
  const number = results(page).getByLabel(zh.crNumber);
  await number.fill('https://chess-results.com/tnr123456.aspx');
  await number.blur();
  // Cleared: the upload made before is what is left to go by.
  await number.fill('');
  await number.blur();
  await results(page).getByRole('button', { name: zh.crExport }).click();
  await passChecks(page);
  await expect(results(page)).toContainText(fill(zh.crSame, '12-20', '123456'));
  const again = page.waitForEvent('download');
  await results(page).getByRole('button', { name: zh.crUpdateThat }).click();
  expect(readFileSync((await (await again).path())!, 'utf8')).toContain('<tournament number="123456">');
});

test('S17 T06 the exported page opens with the network off', async ({ page, context }, info) => {
  const made = await fx(event());
  const [{ text }] = [made.send<{ text: string }>('export', { index: 0, kind: 'page' })];
  const file = info.outputPath('page.html');
  writeFileSync(file, text);
  await context.setOffline(true);
  await page.goto(`file://${file}`);
  await expect(page.locator('body')).toContainText('杨某某');
});
