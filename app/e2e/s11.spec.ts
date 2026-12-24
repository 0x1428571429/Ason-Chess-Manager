// S11: templates, copies, groups, merging and importing, in the window.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { fx, json, openFx } from './fx';
import { open } from './event';

const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true }).click();
const dialog = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name });
const stored = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[]);

/** The app on one event that has not been paired, at its players. */
async function players(page: Page, t: Tournament) {
  await open(page, await fx(t));
  await tab(page, '棋手');
}
const split = async (page: Page) => {
  await page.getByRole('button', { name: '分组', exact: true }).click();
  return dialog(page, '拆分赛事');
};
const imports = async (page: Page, name: string, text: string) => {
  await page.getByRole('button', { name: '导入…' }).click();
  const box = dialog(page, '导入棋手');
  await box.locator('input[type=file]').setInputFiles({ name, mimeType: 'text/csv', buffer: Buffer.from(text) });
  return box;
};

test('S11 T04 a paired event cannot be split, and says why', async ({ page }) => {
  await openFx(page, 'FX-02', { next: true });
  await tab(page, '棋手');
  const button = page.getByRole('button', { name: '分组', exact: true });
  await expect(button).toBeDisabled();
  await expect(page.getByTitle('已经开始编排，不能拆分')).toBeVisible();
});

test('S11-E01 the split button of a running event is greyed with its reason', async ({ page }) => {
  await openFx(page, 'FX-02', { next: true });
  await tab(page, '棋手');
  await expect(page.getByTitle('已经开始编排，不能拆分').getByRole('button')).toBeDisabled();
});

test('S11-E02 players without a birth date hold the split back', async ({ page }) => {
  const t = json('FX-02');
  t.players.slice(0, 3).forEach((p) => { p.birth = ''; });
  await players(page, t);
  const box = await split(page);
  await box.getByLabel('依据').selectOption('birth');
  await expect(box.getByRole('alert')).toContainText('无法归入任何组：3 人');
  await expect(box.getByText('请先给这 3 人补上出生日期，或指定他们进哪一组')).toBeVisible();
  await expect(box.getByRole('button', { name: '拆分', exact: true })).toBeDisabled();
});

test('S11 T-C-78 putting the three into groups by hand lets the split go ahead', async ({ page }) => {
  const t = json('FX-02');
  t.players.slice(0, 3).forEach((p) => { p.birth = ''; });
  await players(page, t);
  const box = await split(page);
  await box.getByLabel('依据').selectOption('birth');
  await box.getByRole('button', { name: '查看' }).click();
  const hand = box.locator('label').filter({ hasText: /Player0[123]/ }).locator('select');
  await expect(hand).toHaveCount(3);
  for (let i = 0; i < 3; i++) await hand.nth(i).selectOption('0');
  await box.getByRole('button', { name: '拆分', exact: true }).click();
  await expect(box).toBeHidden();
  const all = await stored(page);
  expect(all.length).toBeGreaterThan(2);
  expect(all.slice(1).reduce((n, e) => n + e.players.length, 0)).toBe(t.players.length);
});

test('S11 T-C-34 a list of the same, new and bad rows is shown before it goes in', async ({ page }) => {
  const t = json('FX-02');
  await players(page, t);
  const lines = ['name,rating,fide id', ...t.players.slice(0, 20).map((p) => `${p.name},1900,${p.fideId}`),
    ...Array.from({ length: 10 }, (_, i) => `New ${i + 1},1500,${8700001 + i}`), ',1500,', 'Bad Id,1500,x1', 'New 1,1500,8700001'];
  const box = await imports(page, 'more.csv', lines.join('\r\n'));
  await expect(box.getByRole('status')).toContainText('新增 10，更新 20，跳过 3');
  const errors = box.locator('tr[data-status="error"]');
  await expect(errors).toHaveCount(3);
  await expect(errors.nth(0)).toContainText('第 32 行');
  await expect(errors.nth(0)).toContainText('姓名为空');
  await expect(errors.nth(1)).toContainText('FIDE ID 不是数字');
  await expect(errors.nth(2)).toContainText('与前面的行是同一人');
  await box.getByRole('button', { name: '导入', exact: true }).click();
  await expect(box).toBeHidden();
  expect((await stored(page))[0].players).toHaveLength(50);
});

test('S11-E03 the same Uid under another name asks which stands', async ({ page }) => {
  const t = json('FX-02');
  t.players[0] = { ...t.players[0]!, name: '张三', uid: '12345' } as Tournament['players'][number];
  await players(page, t);
  const box = await imports(page, 'list.csv', 'uid,name\n12345,张叁\n');
  await expect(box.getByText('Uid 12345 在本赛事是 张三，在新名单里是 张叁。保留哪个？')).toBeVisible();
  await expect(box.getByRole('button', { name: '用新名单的' })).toBeVisible();
  await box.getByRole('button', { name: '保留现在的' }).click();
  await box.getByRole('button', { name: '导入', exact: true }).click();
  const [event] = await stored(page);
  expect(event!.players).toHaveLength(t.players.length);
  expect(event!.players.filter((p) => p.name === '张三' || p.name === '张叁').map((p) => p.name)).toEqual(['张三']);
});

test('S11-N01 saving all fields warns of contact details and writes them', async ({ page }) => {
  const t = json('FX-02');
  t.players[0]!.contact = '+100000001, one@example.com';
  t.players[1]!.contact = 'two@example.com';
  await players(page, t);
  await page.getByRole('button', { name: '导出 CSV' }).click();
  const center = dialog(page, '打印与导出');
  const note = center.getByText('包含联系方式，请注意保管文件');
  await expect(center.locator('fieldset legend').filter({ hasText: '字段' })).toBeVisible();
  await expect(note).toBeHidden();
  await center.getByRole('button', { name: '全部字段' }).click();
  await expect(note).toBeVisible();
  const [download] = await Promise.all([page.waitForEvent('download'), center.getByRole('button', { name: '保存' }).click()]);
  const text = readFileSync(await download.path(), 'utf8');
  expect(text).toContain('one@example.com');
  expect(text).toContain('two@example.com');
});

test('S11 T01 a saved template starts an event with the same settings', async ({ page }) => {
  const t = json('FX-02');
  t.info = { ...t.info, arbiter: 'Arbiter Test', timeControl: '15+10' };
  t.protectClub = true;
  await players(page, t);
  await tab(page, '设置');
  await page.getByRole('button', { name: '另存为模板…' }).click();
  const box = dialog(page, '另存为模板');
  await box.getByLabel('名称').fill('俱乐部周赛');
  await box.getByRole('button', { name: '保存' }).click();
  await expect(box).toBeHidden();
  await page.getByRole('button', { name: '新建比赛' }).click();
  await page.getByRole('button', { name: /俱乐部周赛/ }).click();
  await page.getByRole('button', { name: '创建' }).click();
  await expect.poll(async () => (await stored(page)).length).toBe(2);
  const [from, made] = await stored(page);
  expect(made!.players).toHaveLength(0);
  expect(made!.rounds).toHaveLength(0);
  expect([made!.roundsPlanned, made!.protectClub, made!.info.arbiter, made!.info.timeControl])
    .toEqual([from!.roundsPlanned, true, 'Arbiter Test', '15+10']);
});

test('S11 T-C-80 a template carries the printed columns, and a new event is blank unless chosen', async ({ page }) => {
  await players(page, json('FX-02'));
  await page.evaluate(() => localStorage.setItem('print.columns.standings', JSON.stringify(['rank', 'name', 'club', 'points'])));
  await tab(page, '设置');
  await page.getByRole('button', { name: '另存为模板…' }).click();
  const box = dialog(page, '另存为模板');
  for (const part of ['赛事设置', '编排设置', '破同分', '打印版式']) await expect(box.getByLabel(part)).toBeChecked();
  await box.getByLabel('名称').fill('带版式');
  await box.getByRole('button', { name: '保存' }).click();
  await expect(box).toBeHidden();
  await page.evaluate(() => localStorage.removeItem('print.columns.standings'));
  await page.getByRole('button', { name: '新建比赛' }).click();
  await expect(page.getByRole('button', { name: /^空白/ })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: /带版式/ }).click();
  await page.getByRole('button', { name: '创建' }).click();
  await expect.poll(async () => (await stored(page)).length).toBe(2);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('print.columns.standings')!))).toEqual(['rank', 'name', 'club', 'points']);
  const made = (await stored(page))[1]!;
  expect([made.players.length, made.rounds.length, made.id !== (await stored(page))[0]!.id]).toEqual([0, 0, true]);
});

test('S11 T02 a copy takes the players and leaves the results', async ({ page }) => {
  await openFx(page, 'FX-02', { next: true });
  await page.getByRole('button', { name: '赛事文件' }).click();
  await page.getByRole('button', { name: '复制赛事' }).click();
  const box = dialog(page, '复制赛事');
  await expect(box.getByLabel('复制棋手')).toBeChecked();
  await expect(box.getByLabel('复制成绩')).not.toBeChecked();
  await box.getByRole('button', { name: '创建' }).click();
  await expect.poll(async () => (await stored(page)).length).toBe(2);
  const made = (await stored(page))[1]!;
  expect(made.name).toBe('FX-02（副本）');
  expect([made.players.length, made.rounds.length]).toEqual([40, 0]);
});

test('S11 T05 merging asks about the same FIDE ID', async ({ page }) => {
  await players(page, json('FX-02'));
  await page.getByRole('button', { name: '赛事文件' }).click();
  await page.getByRole('button', { name: '复制赛事' }).click();
  await dialog(page, '复制赛事').getByRole('button', { name: '创建' }).click();
  await page.getByRole('button', { name: '赛事文件' }).click();
  await page.getByRole('button', { name: '合并赛事' }).click();
  const box = dialog(page, '合并赛事');
  for (const check of await box.getByRole('checkbox').all()) await check.check();
  await expect(box.getByText('只合并棋手，不合并对局。')).toBeVisible();
  await expect(box.getByText('重复的棋手 40 位，请选保留哪一条。')).toBeVisible();
  await box.getByLabel('名称').fill('合并后');
  await box.getByRole('button', { name: '合并棋手到新赛事' }).click();
  await expect.poll(async () => (await stored(page)).length).toBe(3);
  expect((await stored(page))[2]!.players).toHaveLength(40);
});

test('S11 the import window says what it reads, and turns an old Excel file away', async ({ page }) => {
  await players(page, json('FX-02'));
  await page.getByRole('button', { name: '导入…' }).click();
  const box = dialog(page, '导入棋手');
  await expect(box.getByText('支持 Excel（.xlsx）、CSV 和文本文件。')).toBeVisible();
  await box.locator('input[type=file]').setInputFiles({ name: 'old.xls', mimeType: 'application/vnd.ms-excel', buffer: Buffer.from([0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]) });
  await expect(box.getByRole('alert')).toContainText('这是旧版 Excel 文件（.xls），请另存为 .xlsx 或 CSV 再导入。');
});

test('S11 an entry form file joins the waiting list', async ({ page }) => {
  await players(page, { ...json('FX-02'), players: [] });
  const box = await imports(page, 'form.csv', 'form,name,rating,birth,sex,federation,contact\nopen-pairing,Ana Test,1500,2010,f,CHN,a@example.com\n');
  await expect(box.getByRole('status')).toContainText('这是报名文件，导入后进入待审核的报名。');
  await box.getByRole('button', { name: '导入', exact: true }).click();
  await expect(box).toBeHidden();
  const [event] = await stored(page);
  expect([event!.players.length, (event as unknown as { registrations: unknown[] }).registrations.length]).toEqual([0, 1]);
});
