// S33, China: names and pinyin, every group at once, other games, WeChat.
// Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { zh } from '../src/locales/zh';
import { open } from './event';
import { at, fx, json, openFx } from './fx';

const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true }).click();

test('S33-E01 a polyphonic given name asks to be confirmed', async ({ page }) => {
  await openFx(page, { ...json('FX-01'), players: [] });
  await tab(page, '棋手');
  await page.locator('textarea').first().fill('杨乐乐');
  await page.getByRole('button', { name: '添加', exact: true }).click();
  await page.getByRole('button', { name: '自动生成拼音' }).click();
  const cell = page.locator('td.unsure');
  await expect(cell).toHaveAttribute('title', '‘乐’可读 le 或 yue，请确认');
  await cell.getByRole('combobox').selectOption('le');
  await expect(page.locator('td.unsure')).toHaveCount(0);
  await expect(page.getByText('Yang, Lele')).toBeVisible();
});

test('S33-N01 the game defaults to chess', async ({ page }) => {
  await openFx(page, json('FX-01'));
  await tab(page, '设置');
  const game = page.getByLabel('棋种');
  await expect(game.locator('option')).toHaveText(['国际象棋（默认）', '中国象棋', '围棋']);
  await expect(game).toHaveValue('chess');
});

test('S33 T-C-118 xiangqi speaks of first and second', async ({ page }) => {
  await openFx(page, at(1));
  await tab(page, '设置');
  await page.getByLabel('棋种').selectOption('xiangqi');
  await expect(page.getByText(zh.gameRulesPending)).toBeVisible();
  await tab(page, '对阵');
  await expect(page.getByRole('columnheader', { name: '先手' }).first()).toBeVisible();
  await expect(page.getByRole('columnheader', { name: '白方' })).toHaveCount(0);
});

test('S33 T-C-119 go speaks of black and white in its order, and chess is as before', async ({ page }) => {
  await openFx(page, at(1));
  await tab(page, '设置');
  await page.getByLabel('棋种').selectOption('go');
  await tab(page, '对阵');
  await expect(page.getByRole('columnheader', { name: '执黑' }).first()).toBeVisible();
  await tab(page, '设置');
  await page.getByLabel('棋种').selectOption('chess');
  await tab(page, '对阵');
  await expect(page.getByRole('columnheader', { name: '白方' }).first()).toBeVisible();
});

test('S33 T-R2-31 standings head tie-breaks in both languages with the FIDE article', async ({ page }) => {
  await openFx(page, at(3));
  await tab(page, '排名');
  const head = page.getByRole('columnheader', { name: /对手分 \/ Buchholz/ }).first();
  await expect(head).toHaveAttribute('title', /^FIDE Buchholz.* · C\.07 8\.1/);
});

test('S33 T-R2-32 three groups on one screen, and Ctrl+↓ goes to the next group', async ({ page }) => {
  const made = await fx(at(1));
  const groups = ['甲组', '乙组', '丙组'].map((name, i): Tournament => ({ ...at(1), id: `group-${i}`, name, group: '联赛' }));
  made.send('load', { all: groups });
  await open(page, made);
  await tab(page, '对阵');
  await page.getByLabel('全部组别').check();
  for (const name of ['甲组', '乙组', '丙组']) await expect(page.getByRole('region', { name })).toBeVisible();
  await page.getByRole('button', { name: '甲组 台次 1', exact: true }).focus();
  await page.keyboard.press('Control+ArrowDown');
  await expect(page.getByRole('button', { name: '乙组 台次 1', exact: true })).toBeFocused();
  // A result keyed there is that group's, not the open one's.
  const results = () => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[]).map((g) => g.rounds[0]!.boards[0]!.result));
  const before = await results();
  await page.keyboard.press(before[1] === 'draw' ? '1' : '5');
  await expect.poll(async () => (await results())[1]).not.toBe(before[1]);
  expect((await results())[0]).toBe(before[0]);
});

test.describe('in WeChat', () => {
  test.use({
    userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 MicroMessenger/8.0.49',
    viewport: { width: 375, height: 812 }, isMobile: true, hasTouch: true,
  });

  test('S33 T07 the registration page takes an entry from the WeChat browser', async ({ page }) => {
    const made = await fx({ ...json('FX-01'), players: [] });
    const card = (made.saved() as unknown as Tournament[])[0]!.card;
    made.send('set_form', { index: 0, form: { deadline: '2099-12-31T18:00' }, card });
    let asked = 0;
    const html = readFileSync(new URL('../../docs/register.html', import.meta.url), 'utf8');
    await page.route(/\/register(\?[^/]*)?$/, (route) => route.fulfill({ contentType: 'text/html', body: html }));
    await page.route(/\/register\/(form\.json|ask)$/, async (route) => {
      const request = route.request().method() === 'GET' ? { do: 'form' } : route.request().postDataJSON() as object;
      const now = new Date().toISOString().slice(0, 16);
      await route.fulfill({ json: made.send<object>('public', { index: 0, request, now, seed: `s33-${++asked}` }) });
    });
    await page.goto('/register?lang=zh');
    await page.locator('input[name=last]').fill('赵');
    await page.locator('input[name=first]').fill('一');
    await page.getByLabel('出生日期').fill('1990-05-01');
    await page.getByRole('radio', { name: '男' }).check();
    await page.getByLabel('协会代码').fill('CHN');
    await page.getByLabel('手机或邮箱').fill('one@example.com');
    await page.getByRole('checkbox', { name: /我同意报名参赛/ }).check();
    await page.getByRole('button', { name: '提交报名' }).tap();
    await expect(page.locator('input[name=last]')).toHaveCount(0);
    expect(JSON.stringify(made.saved())).toContain('one@example.com');
  });

  test('S33 a guardian is told how a minor\'s name will show', async ({ page }) => {
    const t = { ...json('FX-01'), players: [] } as Tournament;
    const made = await fx({ ...t, office: { ...t.office, online: { number: '', bound: '', auto: false, birthYear: false, minorInitials: true } } });
    const html = readFileSync(new URL('../../docs/register.html', import.meta.url), 'utf8');
    await page.route(/\/register(\?[^/]*)?$/, (route) => route.fulfill({ contentType: 'text/html', body: html }));
    await page.route(/\/register\/(form\.json|ask)$/, (route) => route.fulfill({ json: made.send<object>('public', { index: 0, request: { do: 'form' }, now: '2026-12-25T10:00', seed: 's33-minor' }) }));
    await page.goto('/register?lang=zh');
    await page.getByLabel('出生日期').fill('2016-05-01');
    await expect(page.getByText('成绩网站上未成年人只显示姓和名字首字母。')).toBeVisible();
  });
});
