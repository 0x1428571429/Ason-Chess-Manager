// Online registration, fees and check-in (S21). The arbiter's computer is played
// by the built registration page and the same core. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { localNow } from '../src/lib/signup';
import { confirmPair, event, open } from './event';

const PAGE = new URL('../../docs/register.html', import.meta.url);
type Made = Awaited<ReturnType<typeof event>>;

async function club(players = 0, form: Record<string, unknown> = {}, before?: (made: Made) => void) {
  const made = await event(0, players || 2);
  if (!players) for (const number of [2, 1]) made.send('remove_player', { index: 0, number });
  before?.(made);
  const card = (made.saved() as unknown as Tournament[])[0].card;
  made.send('set_form', { index: 0, form: { deadline: '2099-12-31T18:00', ...form }, card });
  return made;
}

let asked = 0;
const ask = <T>(made: Made, request: object) => made.send<T>('public', { index: 0, request, now: localNow(), seed: `e2e-${++asked}` });
const adult = (name: string, contact = `${name}@example.com`) => ({ name, birth: '1990-01-01', sex: 'f', federation: 'CHN', contact });
const enter = (made: Made, ...names: string[]) => ask<{ players: { token: string; number: number }[] }>(made, { do: 'register', players: names.map((n) => adult(n)) });

/** Serves the registration page as the arbiter's computer does. */
async function serve(page: Page, made: Made) {
  await page.route(/\/register(\?[^/]*)?$/, (route) => route.fulfill({ contentType: 'text/html', body: readFileSync(PAGE, 'utf8') }));
  await page.route(/\/register\/(form\.json|ask)$/, async (route) => {
    const request = route.request().method() === 'GET' ? { do: 'form' } : route.request().postDataJSON() as object;
    try {
      await route.fulfill({ json: ask<object>(made, request) });
    } catch (reason) {
      await route.fulfill({ status: 400, body: String(reason) });
    }
  });
}

async function fill(page: Page, last: string, first: string, contact = 'one@example.com') {
  await page.getByLabel('姓').first().fill(last);
  await page.getByLabel('名', { exact: false }).nth(1).fill(first);
  await page.getByLabel('出生日期').fill('1990-05-01');
  await page.getByRole('radiogroup').getByText('男').click();
  await page.getByLabel('协会代码').fill('CHN');
  await page.getByLabel('手机或邮箱').fill(contact);
}
const consent = (page: Page) => page.getByRole('checkbox', { name: /我同意报名参赛/ }).check();
const submit = async (page: Page) => {
  await consent(page);
  await page.getByRole('button', { name: '提交报名' }).click();
};

/** The arbiter's window on what has arrived, on the players tab. */
async function arbiter(page: Page, made: Made) {
  await open(page, made);
  await page.getByRole('tab', { name: '棋手', exact: true }).click();
}
const stored = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)[0] as Tournament);
const review = (page: Page) => page.locator('section.registrations');

test('S21-B01 the 41st of 40 places joins the waiting list first', async ({ page }) => {
  const made = await club(0, { cap: 40 });
  for (let n = 0; n < 40; n++) enter(made, `Player ${n}`);
  await serve(page, made);
  await page.goto('/register?lang=zh');
  await expect(page.getByText('名额已满，可加入候补')).toBeVisible();
  await fill(page, '赵', '一');
  await submit(page);
  await expect(page.getByText('候补第 1 位')).toBeVisible();
});

test('S21 T-R2-16 a registration without an account enters the review list', async ({ page, context }) => {
  const made = await club();
  await serve(page, made);
  await page.goto('/register?lang=zh');
  await fill(page, '赵', '一');
  await submit(page);
  await expect(page.getByText('报名编号')).toBeVisible();
  const window_ = await context.newPage();
  await arbiter(window_, made);
  const row = review(window_).locator('tbody tr');
  await expect(row).toContainText('赵一');
  await expect(row).toContainText('线上');
  await review(window_).getByRole('checkbox', { name: '赵一' }).check();
  await review(window_).getByRole('button', { name: '接受所选' }).click();
  await expect(review(window_)).toHaveCount(0);
  expect((await stored(window_)).players.map((p) => p.name)).toEqual(['赵一']);
});

test('S21 T-C-21 one contact enters three players at once and pays one total', async ({ page, context }) => {
  const made = await club(0, { payLink: 'https://pay.example/club', rules: { feeCents: 20000 } });
  await serve(page, made);
  await page.goto('/register?lang=zh');
  for (const first of ['一', '二']) {
    await fill(page, '赵', first, 'family@example.com');
    await consent(page);
    await page.getByRole('button', { name: '再添加一位棋手' }).click();
  }
  await fill(page, '赵', '三', 'family@example.com');
  await submit(page);
  await expect(page.getByText('合计 600')).toBeVisible();
  const window_ = await context.newPage();
  await arbiter(window_, made);
  await expect(review(window_).locator('tbody tr')).toHaveCount(3);
  await expect(review(window_).locator('tbody tr').filter({ hasText: 'family@example.com' })).toHaveCount(3);
});

test('S21 T-R2-17 a check-in code read twice says when the first was', async ({ page, context }) => {
  const made = await club(0, {}, (m) => m.send('set_numbering', { index: 0, rules: { checkIn: true } }));
  const token = enter(made, 'Ann Example').players[0].token;
  made.send('decide_registration', { index: 0, place: 0, accept: true });
  await serve(page, made);
  await page.goto(`/register?lang=zh&s=${token}`);
  const code = (await page.locator('.code').textContent())!;
  const window_ = await context.newPage();
  await arbiter(window_, made);
  const box = window_.getByRole('textbox', { name: '签到码' });
  await box.fill(code);
  await box.press('Enter');
  await expect(window_.getByRole('status').filter({ hasText: 'Ann Example 已签到' })).toBeVisible();
  await box.fill(code);
  await box.press('Enter');
  await expect(window_.getByRole('status').filter({ hasText: /已签到 \d\d:\d\d/ })).toBeVisible();
});

test('S21 T-R2-19 a change asked online is shown as a conflict and not applied', async ({ page, context }) => {
  const made = await club();
  const token = enter(made, 'Ann Example').players[0].token;
  made.send('decide_registration', { index: 0, place: 0, accept: true });
  await serve(page, made);
  await page.goto(`/register?lang=zh&s=${token}`);
  await page.getByLabel('组别').fill('U14');
  await page.getByRole('button', { name: '申请修改' }).click();
  await expect(page.getByText('修改已提交，等待裁判处理。')).toBeVisible();
  const window_ = await context.newPage();
  await arbiter(window_, made);
  expect((await stored(window_)).players[0].group ?? '').toBe('');
  await window_.locator('section.changes summary').filter({ hasText: '冲突' }).click();
  await expect(window_.locator('section.changes')).toContainText('U14');
  await window_.getByRole('button', { name: '采用' }).click();
  await expect(window_.locator('section.changes')).toHaveCount(0);
  expect((await stored(window_)).players[0].group).toBe('U14');
});

/** 60 entered, check-in on, 40 checked in. */
const hall = (form: Record<string, unknown> = {}) => club(60, form, (m) => {
  m.send('check_in', { index: 0, numbers: Array.from({ length: 40 }, (_, i) => i + 1), present: true });
  m.send('set_numbering', { index: 0, rules: { checkIn: true } });
});

test('S21 T06 after check-in closes, pairing first lists who is missing', async ({ page }) => {
  await open(page, await hall({ rules: { firstRoundAt: '2020-01-01T09:00' } }));
  await page.keyboard.press('F6');
  await confirmPair(page);
  const gate = page.getByRole('alertdialog', { name: '20 人未签到。' });
  await expect(gate.getByRole('button')).toHaveText(['全部标为第 1 轮不来', '逐个处理', '仍然编排', '取消']);
  await gate.getByRole('button', { name: '逐个处理' }).click();
  await expect(page.getByRole('tab', { name: '棋手', exact: true })).toHaveAttribute('aria-selected', 'true');
  expect((await stored(page)).rounds).toHaveLength(0);
});

test('S21-E01 the 20 missing of 60 are marked away and 40 are paired', async ({ page }) => {
  await open(page, await hall());
  await page.keyboard.press('F6');
  await confirmPair(page);
  await page.getByRole('alertdialog', { name: '20 人未签到。' }).getByRole('button', { name: '全部标为第 1 轮不来' }).click();
  await expect.poll(async () => (await stored(page)).rounds.length).toBe(1);
  const round = (await stored(page)).rounds[0];
  expect(round.boards).toHaveLength(20);
  expect(round.byes.filter((b) => b.kind === 'zero' && b.source === 'noShow')).toHaveLength(20);
});

test('S21 T-C-104 an undelivered confirmation is shown until the address is corrected', async ({ page }) => {
  const made = await club();
  enter(made, 'Ann Example');
  // The stand-in for the mail service: the confirmation came back.
  const all = made.saved() as unknown as Tournament[];
  all[0].registrations[0].signup!.mail = 'undelivered';
  made.send('load', { all });
  await arbiter(page, made);
  await expect(review(page)).toContainText('确认邮件未送达');
  await review(page).getByRole('textbox', { name: '手机或邮箱' }).fill('right@example.com');
  await review(page).getByRole('button', { name: '改邮箱重发' }).click();
  await expect(review(page).getByText('确认邮件未送达')).toHaveCount(0);
  await expect(review(page)).toContainText('right@example.com');
});

test('S21 T-C-105 contacts show only after the player and the captain both agree', async ({ page, context }) => {
  const made = await club(0, { rules: { teamSeekers: true } }, (m) => m.send('team_change', { index: 0, change: { enable: { boards: 4 } } }));
  await serve(page, made);
  await page.goto('/register?lang=zh');
  const seekers = page.locator('.seekers');
  await seekers.getByText('报名找队').first().click();
  const form = seekers.locator('details form');
  await form.getByRole('textbox').nth(0).fill('Ann Example');
  await form.getByRole('textbox').nth(3).fill('ann@private.example');
  await form.getByRole('button', { name: '报名找队' }).click();
  const mine = await seekers.getByRole('link').getAttribute('href');
  const captain = await context.newPage();
  await serve(captain, made);
  await captain.goto('/register?lang=zh');
  await expect(captain.locator('.seekers li')).toContainText('Ann Example');
  await expect(captain.locator('body')).not.toContainText('private.example');
  await captain.getByRole('button', { name: '邀请' }).click();
  await captain.locator('.seekers li').getByRole('textbox').nth(0).fill('Rooks');
  await captain.locator('.seekers li').getByRole('textbox').nth(1).fill('captain@private.example');
  await captain.locator('.seekers li').getByRole('button', { name: '邀请' }).click();
  const theirs = await captain.locator('.seekers').getByRole('link').getAttribute('href');
  await page.goto(`/${mine}&lang=zh`);
  await expect(page.locator('body')).not.toContainText('captain@private.example');
  await page.getByRole('button', { name: '同意并互换联系方式' }).click();
  await expect(page.locator('body')).toContainText('captain@private.example');
  await captain.goto(`/${theirs}&lang=zh`);
  await expect(captain.locator('body')).toContainText('ann@private.example');
});
